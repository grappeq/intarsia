// What the 3D views draw of a bar's clearances: every place along the bar is the core's (`clearancesOnBar`), in the view's own X,
// whose 0 is the first chuck's jaws' tips. Free of the window and of three.js.

import type { AlongBar, BarClearances } from "../core/types";
import { isSlantLie } from "./axisView";

/** The layer's colours: none is one that "Compare with the part" paints. */
export const CLEAR_COLOURS = { never: "#e07a00", neverLight: "#ffd9a0", fit: "#0ea38a" } as const;

/** The bar's section as it lies in the view. `tilt`: at a slant, how far the section is turned about the axis, radians. */
export type Section = { round: true; radius: number } | { round: false; deep: number; high: number; tilt: number };

/** The section of a bar of a view whose axis stands at `axis` (`axisView`), drawn as `lie`. `first`: its depth and height as it first lay. */
export function barSection(round: boolean, axis: { y: number; z: number }, lie: string, first: { depth: number; thickness: number }): Section {
  if (round) return { round: true, radius: -axis.z };
  if (!isSlantLie(lie)) return { round: false, deep: axis.y * 2, high: -axis.z * 2, tilt: 0 };
  const m = lie.split(",").map(Number);
  return { round: false, deep: first.depth, high: first.thickness, tilt: Math.atan2(m[7], m[4]) };
}

export type LegendKind = "never" | "fit" | "deep";

export const LEGEND_WORDS: Record<LegendKind, string> = { never: "Never cut", fit: "A part fits", deep: "Too deep for this bit" };

export interface BarLayer {
  /** The stretches hatched: never cut. */
  never: AlongBar[];
  /** Where a ring stands round the bar: `fit` the ends of where a part fits, `every` the ring that holds for every bit. */
  rings: { x: number; kind: "fit" | "every" }[];
  /** The lines along the bar between the rings of where a part fits. */
  lines: AlongBar | null;
  /** Where the bit does not reach the middle: each stretch it cuts, and how deep it cuts there from the top of the bar. */
  deep: (AlongBar & { cuts: number })[];
  /** The few words on the picture, each at an x, above the bar (1) or below it (-1). */
  labels: { x: number; side: 1 | -1; text: string; kind: LegendKind }[];
  legend: LegendKind[];
  /** One line where the layer has nothing, or not all, to draw. */
  line: string | null;
}

export const NO_BIT = "Pick a bit to see where a part fits";

/** The core's own number, with no more places than it gives. */
const said = (v: number): string => String(+v.toFixed(3));

/** The layer of an answer. `hasTool`: a bit was asked for. `upShown`: the depth is of the side that is up in the view. */
export function barLayer(clear: BarClearances, hasTool: boolean, upShown = true): BarLayer {
  const layer: BarLayer = { never: [], rings: [], lines: null, deep: [], labels: [], legend: [], line: clear.refused ?? clear.noPart ?? (hasTool ? null : NO_BIT) };
  const length = clear.length;
  if (length === null) return layer;
  // Nothing is in the way at a free end: no ring stands there.
  const rings = (of: AlongBar, kind: "fit" | "every") => [{ x: of.from, kind }, ...(clear.farEnd === "none" ? [] : [{ x: of.to, kind }])];
  if (!hasTool) {
    if (!clear.middle) return layer;
    layer.rings = rings(clear.middle, "every");
    layer.labels.push({ x: clear.middle.from, side: -1, text: said(clear.middle.from), kind: "never" });
    return layer;
  }
  layer.never = clear.neverCut;
  const near = clear.neverCut.find((s) => s.from <= 0);
  if (near) layer.labels.push({ x: near.to, side: -1, text: said(near.to), kind: "never" });
  if (clear.part) {
    layer.rings = rings(clear.part, "fit");
    layer.lines = clear.part;
    layer.labels.push({ x: (clear.part.from + clear.part.to) / 2, side: 1, text: `a part fits: ${said(clear.part.from)} to ${said(clear.part.to)} mm`, kind: "fit" });
  }
  // Cut down to the axis, the bit reaches all there is to reach.
  if (upShown) layer.deep = clear.depths.filter((one) => one.boundBy !== "axis" && one.cuts > 0).map(({ from, to, cuts }) => ({ from, to, cuts }));
  // Said once, for the longest.
  const longest = layer.deep.reduce<(typeof layer.deep)[number] | null>((most, one) => (most && most.to - most.from >= one.to - one.from ? most : one), null);
  if (longest) layer.labels.push({ x: longest.from + (longest.to - longest.from) * 0.62, side: -1, text: `to ${said(longest.cuts)} deep`, kind: "deep" });
  if (layer.never.length > 0) layer.legend.push("never");
  if (layer.lines) layer.legend.push("fit");
  if (layer.deep.length > 0) layer.legend.push("deep");
  return layer;
}
