// The reach of one bit drawn in the bar's side picture, and the line said under it, from the core's answer (`reachOnBar`). No geometry
// is worked out here: every depth and length is the core's, only rounded as it is said, and stretches said with the same depth are
// drawn as one. Free of the window.

import type { BarReach, ReachStretch } from "../core/types";

type Bound = NonNullable<ReachStretch["boundBy"]>;

/** A depth is never said deeper than it is, a length to stick out never shorter. */
const depth = (v: number): number => Math.floor(v * 10 + 1e-6) / 10;
const out = (v: number): number => Math.ceil(v * 10 - 1e-6) / 10;
const mm = (v: number): string => String(Math.round(v * 10) / 10);

export interface Zone {
  /** X of the tool's middle from the bar's end in the chuck, mm, as the core counts it. */
  from: number;
  to: number;
  /** How deep the tool cuts, to 0.1 mm down; null where no tool goes. */
  cuts: number | null;
  bounds: Bound[];
}

/** The stretches, neighbours said with the same depth, or with no tool, as one. */
export function reachZones(stretches: ReachStretch[]): Zone[] {
  const zones: Zone[] = [];
  for (const s of stretches) {
    const cuts = s.cuts === null ? null : depth(s.cuts);
    const last = zones.at(-1);
    const bounds = s.boundBy === null ? [] : [s.boundBy];
    if (last && last.cuts === cuts) {
      last.to = s.to;
      last.bounds = [...new Set([...last.bounds, ...bounds])];
    } else {
      zones.push({ from: s.from, to: s.to, cuts, bounds });
    }
  }
  return zones;
}

/** Where the picture has what the layer is drawn over, in its own units. */
export interface Frame {
  /** Where X 0 of the core's stretches is, and how far a mm of the bar goes along. */
  originX: number;
  kx: number;
  /** The bar's axis, and how far a mm goes down. */
  axisY: number;
  ky: number;
  /** The words' size, and about how wide one character is as a part of it. */
  font: number;
}

export interface LayerRect {
  kind: "reach" | "nocut";
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface LayerLabel {
  text: string;
  /** The middle of the words, and their baseline. */
  x: number;
  y: number;
}

export interface Layer {
  rects: LayerRect[];
  /** Along the deepest the tool cuts, a stretch at a time. */
  lines: { x0: number; x1: number; y: number }[];
  labels: LayerLabel[];
}

const WIDE = 0.6;
const NO_CUT = "no cut";

/**
 * The zones over the picture: the depth from the bar's surface down, never past the axis, and `no cut` over the whole bar where no
 * tool goes. The numbers stand under the axis, where nothing is shaded as cut; those that would meet go a line lower.
 */
export function reachLayer(reach: BarReach, frame: Frame): Layer {
  const { originX, kx, axisY, ky, font } = frame;
  const zones = reachZones(reach.stretches);
  const layer: Layer = { rects: [], lines: [], labels: [] };
  if (zones.length === 0) return layer;
  const x = (at: number) => originX + at * kx;
  const surface = axisY - reach.axisDepth * ky;
  const [left, right] = [x(zones[0].from), x(zones.at(-1)!.to)];
  /** The right end of the last words on each line. */
  const taken: number[] = [];
  for (const zone of zones) {
    const [x0, x1] = [x(zone.from), x(zone.to)];
    if (zone.cuts === null) {
      layer.rects.push({ kind: "nocut", x: x0, width: x1 - x0, y: surface, height: 2 * (axisY - surface) });
    } else {
      const deep = Math.min(zone.cuts, reach.axisDepth) * ky;
      if (deep > 0) {
        layer.rects.push({ kind: "reach", x: x0, width: x1 - x0, y: surface, height: deep });
        layer.lines.push({ x0, x1, y: surface + deep });
      }
    }
    const text = zone.cuts === null ? NO_CUT : mm(zone.cuts);
    const half = (text.length * WIDE * font) / 2;
    const middle = Math.min(Math.max((x0 + x1) / 2, left + half), right - half);
    let row = 0;
    while (taken[row] !== undefined && middle - half < taken[row] + 0.3 * font) row++;
    taken[row] = middle + half;
    layer.labels.push({ text, x: middle, y: axisY + font * 1.1 * (row + 1) });
  }
  return layer;
}

/** What ends a depth, as the "?" says it. */
const ENDS: Record<Bound, string> = {
  axis: "the axis",
  collet: "the collet",
  housing: "the spindle's housing",
  cuttingLength: "the cutting edges",
  shank: "the shank",
};

export interface ReachLine {
  line: string;
  /** The longer of it, in the "?". */
  detail: string | null;
  /** The core refuses: the line is its words. */
  refused: boolean;
}

/** The line a fact at a time, to be shown one under another. */
export const sentences = (line: string): string[] => line.split(/(?<=\.) (?=[A-Z])/);

/** The first thing a refusal says, up to where it goes on to say why or what to do. */
function first(refusal: string): string {
  const cut = /: |\. (?=[A-Z"])/.exec(refusal);
  return cut ? `${refusal.slice(0, cut.index)}.` : refusal;
}

/** How the words go beside a picture that has "no cut" stretches; null where it has none. */
function noCut(zones: Zone[], twoChucks: boolean): { where: string; beside: string } | null {
  if (zones.every((z) => z.cuts !== null)) return null;
  const [first, last] = [zones[0].cuts === null, zones.at(-1)!.cuts === null];
  const inner = zones.slice(1, -1).some((z) => z.cuts === null);
  if (!inner && first && last) return twoChucks ? { where: "between the jaws", beside: "no cut beside them" } : { where: "between what holds the bar", beside: "no cut beside it" };
  if (!inner && first) return { where: "past the jaws", beside: "no cut beside them" };
  if (!inner && last) return { where: "up to the far end", beside: "no cut there" };
  return { where: "where it cuts", beside: "no cut elsewhere" };
}

/** The depths along the bar in words, `ways` having both chucks' jaws where there are two. */
function depths(zones: Zone[], twoChucks: boolean): string | null {
  const open = zones.filter((z): z is Zone & { cuts: number } => z.cuts !== null);
  if (open.length === 0) return null;
  const all = open.map((z) => z.cuts);
  const [least, most] = [Math.min(...all), Math.max(...all)];
  const word = (v: number) => (v === 0 ? "nothing" : mm(v));
  if (most === 0) return "nothing anywhere";
  const none = noCut(zones, twoChucks);
  if (least === most) return none ? `${mm(most)} ${none.where}, ${none.beside}` : `${mm(most)} all along`;
  const centre = (open[0].from + open.at(-1)!.to) / 2;
  const middle = open.find((z) => z.from <= centre && centre <= z.to)?.cuts;
  const beside = [open[0].cuts, ...(twoChucks ? [open.at(-1)!.cuts] : [])];
  if (middle === most && beside.includes(least)) {
    return none ? `${mm(most)} in the middle, ${word(least)} toward the jaws, ${none.beside}` : `${mm(most)} in the middle, ${word(least)} beside the jaws`;
  }
  const span = `from ${word(least)} to ${mm(most)}`;
  return none ? `${span} ${none.where}, ${none.beside}` : `${span} along the bar`;
}

/** The line under the picture, or null where the core says nothing to put in it. */
export function reachLine(reach: BarReach, twoChucks: boolean): ReachLine | null {
  if (reach.refused !== null) {
    const line = first(reach.refused);
    return { line, detail: line === reach.refused ? null : reach.refused, refused: true };
  }
  const zones = reachZones(reach.stretches);
  if (zones.length === 0) return null;
  const said = depths(zones, twoChucks);
  if (said === null) return { line: "No tool goes anywhere along the bar.", detail: reach.stretches.find((s) => s.why !== null)?.why ?? null, refused: false };
  const bounds = [...new Set(zones.flatMap((z) => z.bounds))];
  const edges = reach.cuttingLength;
  const stuck = reach.stickOut === null ? "It" : `Sticking out ${mm(depth(reach.stickOut))}, it`;
  const sentences = [edges === null ? `${stuck} has room for ${said}.` : `${stuck} cuts ${said}.`];
  if (edges === null) sentences.push("How long its cutting edges are is not known, so nor is how deep it cuts.");
  else if (bounds.includes("cuttingLength")) sentences.push(`Its cutting edges are ${mm(depth(edges))} long.`);
  if (bounds.includes("shank")) sentences.push("Its shank is wider than the bit.");
  const need = reach.toTheAxis === null ? null : out(reach.toTheAxis);
  if (need !== null) {
    if (reach.most !== null && need > reach.most + 1e-9) sentences.push(`To reach the axis everywhere it must be out ${mm(need)}, and no file lets it out more than ${mm(depth(reach.most))}.`);
    else if (edges !== null && edges < reach.axisDepth) sentences.push(`Out ${mm(need)} puts the tip at the axis everywhere, deeper than it cuts.`);
    else sentences.push(`Out ${mm(need)} to reach the axis everywhere.`);
  }
  const counted = reach.stickOut === null ? "Counted with the bit out as far as each cut needs" : "Counted with the bit as far out as a file on this bar lets it";
  const ends = bounds.map((b) => ENDS[b]).join(", ");
  return {
    line: sentences.join(" "),
    detail: `What ends the depth: ${ends}. ${counted}, over the bar as no step has cut it. Depths are from the top of the bar, mm.`,
    refused: false,
  };
}
