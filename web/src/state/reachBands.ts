// The reach drawn as bands over the flat drawing of a bar on the 4th axis: what the core's answers (`reachOnBar`, `stepCuts`) are
// asked with and how they are read. Every depth, refusal and stick-out is the core's: this only says where the tool's middle goes for
// a shape, as the core asks it, and merges what comes back. Free of the window, so that it can be tested.

import type { AtReachSpot, BarReach, Design, DesignRegion, ReachSpot, ReachStretch, ShapeCut, Side, Step, Task, Tool } from "../core/types";
import { linesOf } from "./arrange";
import { lieOfAngle } from "../model/lie";
import { laidPlace } from "../model/asLies";
import { coreAngle } from "../model/slant";
import { levelsOf } from "../model/levels";
import { fmt } from "./model";
import { onBoard } from "./tabPlaces";

/** To one place, down, so that a depth is never said to be more than it is. */
const down = (value: number): number => Math.floor(value * 10 + 1e-6) / 10;
/** To one place, up: how far to stick a bit out is never said to be less than it is. */
const up = (value: number): number => Math.ceil(value * 10 - 1e-6) / 10;

export type BandKind = "none" | "shallow" | "full";

/** A band across the bar from X `from` to X `to`, of where the tool's middle goes, mm. */
export interface Band {
  from: number;
  to: number;
  kind: BandKind;
  /** How deep the tool cuts there, to a tenth down; 0 where no cut is. */
  depth: number;
  /** "to 6", "no cut", or null: the band that cuts deepest is mostly left clear. */
  label: string | null;
}

/**
 * The bands of a bar `length` long from the core's stretches: neighbours of one depth are one, and before the first stretch and after
 * the last no tool goes. The deepest is clear, with one label on its widest band. None where the core gives no stretches.
 */
export function bandsOf(stretches: readonly ReachStretch[], length: number): Band[] {
  if (stretches.length === 0) return [];
  const raw: { from: number; to: number; depth: number }[] = [];
  const first = stretches[0];
  const last = stretches[stretches.length - 1];
  if (first.from > 0) raw.push({ from: 0, to: first.from, depth: 0 });
  for (const s of stretches) raw.push({ from: s.from, to: s.to, depth: s.cuts === null ? 0 : down(s.cuts) });
  if (last.to < length) raw.push({ from: last.to, to: length, depth: 0 });
  const merged: typeof raw = [];
  for (const band of raw) {
    const before = merged[merged.length - 1];
    if (before && before.depth === band.depth) before.to = band.to;
    else merged.push({ ...band });
  }
  const most = Math.max(...merged.map((b) => b.depth));
  const widest = merged.filter((b) => b.depth === most).reduce((a, b) => (b.to - b.from > a.to - a.from ? b : a));
  return merged.map((band) => {
    const kind: BandKind = band.depth <= 0 ? "none" : band.depth < most ? "shallow" : "full";
    const label = kind === "none" ? "no cut" : kind === "shallow" || band === widest ? `to ${fmt(band.depth)}` : null;
    return { ...band, kind, label };
  });
}

/**
 * Which row each band's label stands in, so that the labels of narrow bands do not run into one another: `charWidth` and `gap` in mm
 * of the picture. Null for a band with no label.
 */
export function labelRows(bands: readonly Band[], charWidth: number, gap: number): (number | null)[] {
  const ends: number[] = [];
  return bands.map((band) => {
    if (band.label === null) return null;
    const half = (band.label.length * charWidth) / 2;
    const middle = (band.from + band.to) / 2;
    let row = ends.findIndex((end) => middle - half >= end + gap);
    if (row < 0) row = ends.length;
    ends[row] = middle + half;
    return row;
  });
}

/** True where the bar lies with the face its drawing is of up or down, so that the drawing's Y is a place across the bar. */
export const flatOrOver = (angle: number): boolean => coreAngle(angle) === 0 || coreAngle(angle) === 180;

/**
 * How far the tool's middle goes from a shape's outline, outward where more than 0: never nearer the outline than the build lets it
 * go. `side`: the side this shape's cut is on. `allowance`: what a roughing pass stays further out by.
 */
function off(task: Task, tool: Tool, side: Side | undefined, allowance: number): number {
  const r = tool.diameter / 2;
  if (task.type !== "contour") return -r;
  // A V-bit's and a ball's groove is narrower than the bit: the outline itself covers where its middle goes inside.
  const grooves = tool.kind === "v_bit" || tool.kind === "ball_end";
  if (side === "outside") return r + Math.max(0, allowance);
  return side === "inside" && !grooves ? -r : 0;
}

/** How deep a drill's point goes below where it cuts its full width, as the core's `drill_point`: 0 for any other bit. */
export const drillPoint = (tool: Tool): number => (tool.kind === "drill" ? tool.diameter / 2 / Math.tan((((tool.tipAngle ?? 118) / 2) * Math.PI) / 180) : 0);

/** How deep the build takes the tool's tip for a cut, mm below the surface; null where the cut has no depth of its own. */
function tipDepth(task: Task, tool: Tool, cut: ShapeCut, throughDepth: number): number | null {
  const base = cut.end ?? cut.depth ?? (cut.through ? throughDepth : null);
  if (base === null || task.type !== "drill") return base;
  // Of a part's hole the point is added to whatever it ends at: never less than what is drilled.
  const full = !!task.fromModel || cut.through || task.depthOf === "full_width";
  return full ? base + drillPoint(tool) : base;
}

/** Why the shapes of this step are not marked at all, in a few words; null where they are. */
export function notMarked(task: Task, angle: number): string | null {
  if (task.type === "chamfer") return "Chamfers are not marked.";
  if (task.type === "thread") return "Threads are not marked.";
  if (task.type === "vcarve" || task.type === "flat") return "Inlays are not marked.";
  if (task.type === "pocket" && task.fromModel?.toModel) return "A pocket down to the part is not marked.";
  return flatOrOver(angle) ? null : `Not marked with the bar at ${fmt(coreAngle(angle))}°.`;
}

/** A pocket of a part's outline that runs out past an open edge into the waste round it, which the drawing does not hold. */
function runsOut(task: Task, region: DesignRegion): boolean {
  const feature = region.feature;
  return task.type === "pocket" && !!task.fromModel && (task.fromModel.margin ?? 6) > 0 && feature?.kind === "outline" && !!feature.areas?.some((area) => area.open);
}

/** What is said of the shapes of the step left unmarked among marked ones; null where none is. */
export function leftOut(design: Design, task: Task, cuts: readonly ShapeCut[]): string | null {
  const out = cuts.filter((cut) => {
    const region = design.regions.find((r) => r.id === cut.shape);
    return !region || runsOut(task, region);
  });
  if (out.length === 0) return null;
  return `${out.length === 1 ? `Shape ${out[0].shape} is` : `Shapes ${out.map((c) => c.shape).join(", ")} are`} not marked: cut past the part's open edges.`;
}

/** How far beyond the rectangle round its shapes a facing reaches, as the core's `facing_margin`. */
export function facingMargin(steps: readonly Step[], step: Step): number {
  if (step.task.type !== "facing") return 0;
  if (!step.task.marginAuto) return step.task.margin;
  const margins = steps
    .filter((other) => other.regionIds.some((id) => step.regionIds.includes(id)))
    .flatMap((other) => (other.task.type === "vcarve" ? [other.task.plugMargin] : other.task.type === "flat" && other.task.insertStyle === "backer" ? [other.task.insertMargin] : []));
  return margins.length > 0 ? Math.max(...margins) : step.task.margin;
}

export interface ShapeSpot {
  /** `WHOLE` for a facing of the whole stock, which has no shape to outline. */
  shape: number;
  spot: ReachSpot;
  /** A drill's hole right through the material: `spot` goes as deep as the drill does (`throughAsk`). */
  through?: boolean;
}

export const WHOLE = -1;

/**
 * What to ask of a facing with no shapes, which cuts the whole of the bar between what holds it: the rectangle of the drawing, the
 * stop beyond it, to the step's depth; along the bar no further than the core's stretches say a tool goes (a wall's keep-off is the
 * core's to say, and the facing itself stops short of it). Where no tool goes anywhere the bar's middle is asked, for the core's line.
 */
export function wholeSpot(task: Task, tool: Tool, stretches: readonly ReachStretch[], plan: [number, number]): ShapeSpot[] {
  if (task.type !== "facing") return [];
  const beyond = task.stop === "inside" ? -tool.diameter / 2 : task.stop === "past" ? (task.stopPast ?? 0) : 0;
  const open = stretches.filter((s) => s.cuts !== null);
  // Just inside: the stretches' ends are said to a thousandth.
  const inset = 0.01;
  const middle = plan[0] / 2;
  const from = open.length > 0 ? Math.max(open[0].from + inset, -beyond) : middle;
  const to = open.length > 0 ? Math.min(open[open.length - 1].to - inset, plan[0] + beyond) : middle;
  // A depth at or above the surface cuts only what stands over it: asked at the surface, for the walls.
  const depth = Math.max(task.depth, 0.001);
  return [{ shape: WHOLE, spot: { from, to: Math.max(from, to), across: span(0, plan[1], beyond), depth } }];
}

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

function boxOfRing(design: Design, region: DesignRegion, ring: readonly [number, number][]): Box {
  const points = ring.map((p) => onBoard(design, region, p));
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const [x, y] = [Math.min(...xs), Math.min(...ys)];
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

/** From where to where the tool's middle goes over one side of a box: a shape narrower than the tool keeps its middle. */
const span = (from: number, size: number, by: number): [number, number] => (size + 2 * by < 0 ? [from + size / 2, from + size / 2] : [from - by, from + size + by]);

/**
 * What to ask the core of each of a step's shapes: where the tool's middle goes, along the bar and across it in the frame it is cut
 * in there, and how deep, as the core's cuts say and as the build goes past them (a drill's point, a facing's rectangle, a roughing
 * pass). Nothing for a step `notMarked` gives words for, nor for a shape `leftOut` names.
 */
export function shapeSpots(of: {
  design: Design;
  task: Task;
  tool: Tool;
  cuts: readonly ShapeCut[];
  /** The bar's width and depth as it first lay, mm: what the drawing is of. */
  plan: [number, number];
  angle: number;
  throughDepth: number;
  /** The step's shapes, the margin of a facing and the finishing allowance of a contour: left out, the cuts' own and none. */
  regionIds?: number[];
  margin?: number;
  allowance?: number;
}): ShapeSpot[] {
  const { design, task, tool, cuts, plan, angle, throughDepth } = of;
  if (notMarked(task, angle) !== null) return [];
  const lie = lieOfAngle(angle);
  const ids = of.regionIds ?? cuts.map((c) => c.shape);
  // An open line has no inside and no outside: with one among them the whole contour runs on the line.
  const onLine = task.type === "contour" && linesOf(design, ids).length > 0;
  const turned = (box: Box): Box => (coreAngle(angle) === 180 ? laidPlace(lie, plan, box) : box);
  const out: ShapeSpot[] = [];
  const push = (shape: number, box: Box, by: number, depth: number, through = false) => {
    // A drill goes to the centre of area of its shape, which the core alone works out: the whole of the box is asked, which holds it.
    const reach = task.type === "drill" ? 0 : by;
    const [from, to] = span(box.x, box.width, reach);
    out.push({ shape, spot: { from, to, across: span(box.y, box.height, reach), depth }, ...(through ? { through } : {}) });
  };
  if (task.type === "facing") {
    // One rectangle is cut, round all the shapes, the margin beyond it.
    const boxes = design.regions.filter((r) => ids.includes(r.id)).map((r) => boxOfRing(design, r, r.outer));
    const depth = Math.max(...cuts.map((c) => c.depth ?? (c.through ? throughDepth : 0)));
    if (boxes.length === 0 || cuts.length === 0) return [];
    const margin = of.margin ?? task.margin;
    const beyond = task.stop === "inside" ? -tool.diameter / 2 : task.stop === "past" ? (task.stopPast ?? 0) : 0;
    const [x, y] = [Math.min(...boxes.map((b) => b.x)), Math.min(...boxes.map((b) => b.y))];
    const rect = { x: x - margin, y: y - margin, width: Math.max(...boxes.map((b) => b.x + b.width)) - x + 2 * margin, height: Math.max(...boxes.map((b) => b.y + b.height)) - y + 2 * margin };
    for (const cut of cuts) push(cut.shape, turned(rect), beyond, depth);
    return out;
  }
  for (const cut of cuts) {
    const region = design.regions.find((r) => r.id === cut.shape);
    if (!region || cut.nothingToCut !== undefined || runsOut(task, region)) continue;
    const side = onLine ? "on" : (cut.side ?? (task.type === "contour" ? task.side : undefined));
    // A drill's hole through the material is no cut "deeper than the stock": see `throughAsk`. An end mill's is refused nothing for that.
    const through = task.type === "drill" && tool.kind === "drill" && cut.through;
    const ask = (ring: readonly [number, number][], depth: number) => push(cut.shape, turned(boxOfRing(design, region, ring as [number, number][])), off(task, tool, side, of.allowance ?? 0), depth, through);
    const levels = cut.levels ? levelsOf(region) : [];
    if (levels.length > 0) {
      for (const level of cut.levels!) {
        const area = levels.find((a) => a.key === level.key);
        if (level.nothingToCut === undefined) ask(area?.outer ?? region.outer, level.depth);
      }
    } else {
      const depth = tipDepth(task, tool, cut, throughDepth);
      if (depth !== null) ask(region.outer, depth);
    }
  }
  return out;
}

/** What the core says of a cut deeper than the material, of a tool that is not to go through it (`past_the_stock`). */
const PAST_THE_STOCK = /^The cut is .* but the stock is only .* thick\./;

/**
 * A drill's hole through the material, asked twice, since a spot cannot say that it goes through: `spot`, as deep as the drill goes,
 * for how far the bit must be out and what its edges do not reach; and this, just short of the material's thickness, for what comes too
 * near there, which the core does not ask once it has called a cut too deep.
 */
export const throughAsk = (spot: ReachSpot, thickness: number): ReachSpot => ({ ...spot, depth: thickness - 0.001 });

/** The two answers as one, without the line that the cut is deeper than the material. */
export function throughAnswer(deep: AtReachSpot, short: AtReachSpot, most: number | null, bit: string): AtReachSpot {
  const stickOut = deep.stickOut === null || short.stickOut === null ? null : Math.max(deep.stickOut, short.stickOut);
  const refused = [...new Set([...short.refused, ...deep.refused.filter((line) => !PAST_THE_STOCK.test(line))])];
  // Refused for nothing but what no file can do: it cannot stick out as far as the bottom of the hole asks.
  if (refused.length === 0 && (stickOut === null || (most !== null && stickOut > most + 1e-9))) refused.push(`"${bit}" comes too near the bar or what holds it at the bottom of the hole.`);
  return { stickOut, refused, uncutBar: deep.uncutBar || short.uncutBar };
}

/**
 * The one through hole the two asks cannot judge: a shank wider than the drill from a shoulder between the material's thickness and the
 * drill's depth, with no cutting length typed. The core's line of it stands behind the one that is dropped; with a length typed, which is
 * no longer than the shoulder, the line of the edges is given instead.
 */
export function shoulderUnjudged(tool: Tool, spots: readonly ShapeSpot[], thickness: number): boolean {
  const neck = tool.shoulderLength;
  return tool.fluteLength == null && neck != null && tool.shankDiameter > tool.diameter && spots.some((s) => s.through && neck >= thickness - 0.001 && neck < s.spot.depth);
}

/** The first thing a line of the core says, up to its first colon or full stop outside a tool's name in quotes. */
export function shortLine(line: string): string {
  const found = /^(?:"[^"]*"|[^":.]|[.:](?!\s|$)|")*/.exec(line);
  const short = (found ? found[0] : line).trim();
  return short === "" ? line : `${short}.`;
}

/** What the overlay marks and says. `line` is short; `detail` holds the core's lines whole. */
export interface Said {
  marked: number[];
  line: string | null;
  detail: string | null;
  /** The core refuses altogether: the bands are no go-ahead. */
  stopped?: boolean;
  /** A facing of the whole stock is refused: nothing to outline. */
  whole?: boolean;
}

const NOTHING_SAID: Said = { marked: [], line: null, detail: null };

/** What a core's answer says of the step: the shapes refused where they lie, or why no step is cut on the bar at all. */
export function said(reach: BarReach, asked: readonly ShapeSpot[], answers: readonly AtReachSpot[] = reach.spots, bit?: string): Said {
  // No step is cut on the bar at all: every shape would be refused in this one line, wherever it lies. A line that names the bit first is
  // of how this bit sits, and another bit may be cut with.
  if (reach.refused !== null) {
    const own = bit !== undefined && reach.refused.startsWith(`"${bit}"`);
    const first = own ? "No file is made with this bit until this is put right:" : "No step is cut on the 4th axis until this is put right:";
    return { marked: [], line: `${first} ${shortLine(reach.refused)}`, detail: reach.refused, stopped: true };
  }
  const refused = asked.flatMap((one, i) => (answers[i] && answers[i].refused.length > 0 ? [{ shape: one.shape, answer: answers[i] }] : []));
  if (refused.length === 0) return NOTHING_SAID;
  const marked = [...new Set(refused.map((r) => r.shape))].filter((shape) => shape !== WHOLE).sort((a, b) => a - b);
  const lines = [...new Set(refused.flatMap((r) => r.answer.refused))];
  // How far out it must be, where that is further than the bit is now.
  const needs = refused.flatMap((r) => (r.answer.stickOut === null ? [] : [r.answer.stickOut]));
  const need = needs.length > 0 ? up(Math.max(...needs)) : null;
  let out = "";
  if (need !== null && reach.stickOut !== null && need > reach.stickOut) {
    out = reach.most !== null && need > reach.most + 1e-9 ? ` It needs ${fmt(need)} mm out; this bit can be ${fmt(down(reach.most))} at most.` : ` Stick it out ${fmt(need)} mm.`;
  }
  const whole = refused.some((r) => r.shape === WHOLE);
  const which = `${whole ? "The facing" : marked.length === 1 ? `Shape ${marked[0]}` : `Shapes ${marked.join(", ")}`}${bit === undefined || refused[0].answer.refused[0].includes(bit) ? "" : ` with ${bit}`}`;
  const uncut = refused.some((r) => r.answer.uncutBar) ? " Counted over the bar as no step has cut it." : "";
  return { marked, line: `${which}: ${shortLine(refused[0].answer.refused[0])}${out}`, detail: `${lines.join(" ")}${uncut}`, ...(whole ? { whole } : {}) };
}

/** The overlay's lines, one fact each: how far out the bit is counted, what N is where no cutting length is typed, the shapes. */
export function toldFacts(reach: BarReach | null, told: { said: Said; also: readonly string[]; note: string | null }): string[] {
  const bar = reach !== null && reach.refused === null;
  return [
    bar && reach.stickOut !== null ? `Counted with the bit out ${fmt(down(reach.stickOut))} mm, the most a file lets it.` : null,
    bar && reach.cuttingLength === null ? "Cutting length not typed: N is the room, not what it cuts." : null,
    told.said.line,
    ...told.also,
    told.note,
  ].filter((line): line is string => line !== null);
}
