// The reach drawn as bands over the flat drawing of a bar on the 4th axis: what the core's answers (`reachOnBar`, `stepCuts`) are
// asked with and how they are read. Every depth, refusal and stick-out is the core's: this only says where the tool's middle goes for
// a shape, as the core asks it, and merges what comes back. Free of the window, so that it can be tested.

import type { AtReachSpot, BarReach, Design, DesignRegion, ReachSpot, ReachStretch, ShapeCut, Task, Tool } from "../core/types";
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

/** How far the tool's middle goes from a shape's outline: outward where more than 0. */
function off(task: Task, tool: Tool): number | null {
  const r = tool.diameter / 2;
  switch (task.type) {
    case "pocket":
    case "drill":
    case "thread":
      return -r;
    case "contour":
      return task.side === "outside" ? r : task.side === "inside" ? -r : 0;
    case "facing":
      return 0;
    default:
      // A chamfer's depth is its bit's: it is not asked here.
      return null;
  }
}

export interface ShapeSpot {
  shape: number;
  spot: ReachSpot;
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
 * in there, and how deep, as the core's cuts say. A cut right through goes `throughDepth` deep. Empty at an angle where the drawing's
 * Y is no place across the bar.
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
}): ShapeSpot[] {
  const { design, task, tool, cuts, plan, angle, throughDepth } = of;
  const by = off(task, tool);
  if (by === null || !flatOrOver(angle)) return [];
  const lie = lieOfAngle(angle);
  const out: ShapeSpot[] = [];
  for (const cut of cuts) {
    const region = design.regions.find((r) => r.id === cut.shape);
    if (!region || cut.nothingToCut !== undefined) continue;
    const ask = (ring: readonly [number, number][], depth: number) => {
      let box = boxOfRing(design, region, ring as [number, number][]);
      if (coreAngle(angle) === 180) box = laidPlace(lie, plan, box);
      // A drill goes to the middle of its hole.
      const [from, to] = task.type === "drill" ? [box.x + box.width / 2, box.x + box.width / 2] : span(box.x, box.width, by);
      const across: [number, number] = task.type === "drill" ? [box.y + box.height / 2, box.y + box.height / 2] : span(box.y, box.height, by);
      out.push({ shape: cut.shape, spot: { from, to, across, depth } });
    };
    const levels = cut.levels ? levelsOf(region) : [];
    if (levels.length > 0) {
      for (const level of cut.levels!) {
        const area = levels.find((a) => a.key === level.key);
        if (area && level.nothingToCut === undefined) ask(area.outer, level.depth);
      }
    } else {
      const depth = cut.depth ?? (cut.through ? throughDepth : null);
      if (depth !== null) ask(region.outer, depth);
    }
  }
  return out;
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
}

const NOTHING_SAID: Said = { marked: [], line: null, detail: null };

/** What a core's answer says of the step: the shapes refused where they lie, or why no step is cut on the bar at all. */
export function said(reach: BarReach, asked: readonly ShapeSpot[], answers: readonly AtReachSpot[] = reach.spots): Said {
  // No step is cut on the bar at all: every shape would be refused in this one line, wherever it lies.
  if (reach.refused !== null) return { marked: [], line: shortLine(reach.refused), detail: reach.refused };
  const refused = asked.flatMap((one, i) => (answers[i] && answers[i].refused.length > 0 ? [{ shape: one.shape, answer: answers[i] }] : []));
  if (refused.length === 0) return NOTHING_SAID;
  const marked = [...new Set(refused.map((r) => r.shape))].sort((a, b) => a - b);
  const lines = [...new Set(refused.flatMap((r) => r.answer.refused))];
  // How far out it must be, where that is further than the bit is now.
  const needs = refused.flatMap((r) => (r.answer.stickOut === null ? [] : [r.answer.stickOut]));
  const need = needs.length > 0 ? up(Math.max(...needs)) : null;
  let out = "";
  if (need !== null && reach.stickOut !== null && need > reach.stickOut) {
    out = reach.most !== null && need > reach.most + 1e-9 ? ` It needs ${fmt(need)} mm out; this bit can be ${fmt(down(reach.most))} at most.` : ` Stick it out ${fmt(need)} mm.`;
  }
  const which = marked.length === 1 ? `Shape ${marked[0]}` : `Shapes ${marked.join(", ")}`;
  const uncut = refused.some((r) => r.answer.uncutBar) ? " Counted over the bar as no step has cut it." : "";
  return { marked, line: `${which}: ${shortLine(refused[0].answer.refused[0])}${out}`, detail: `${lines.join(" ")}${uncut}` };
}
