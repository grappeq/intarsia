// The outline of a turned part, for the picture of its panel: what `turnedOutline` of the core answers, and the one place it is called.
// Given the module of the core, so that it can be tried without one.

import type { PlacedModel, Project } from "./types";

export interface TurnedOutline {
  /** Why there is none, in words; the rest is then empty. */
  error: string | null;
  /** Where the part's low end lies along the bar, mm from the bar's end in the chuck. */
  low: number;
  /** The part's length, mm. */
  length: number;
  /** The outline from the low end up: [mm from the part's low end, mm from the axis]. A shoulder is two points at one place. */
  points: [number, number][];
  /** The places a handle catches on, mm from the part's low end, in order, both ends among them. */
  corners: number[];
  /** Where the part is not round, mm from its low end. */
  notRound: { from: number; to: number }[];
  /** The bar. `reaches`: from the axis as it turns. `jaws`: where the jaws end; `farHeld`: whether anything holds its far end. All along the bar from its end in the chuck. */
  bar: { length: number; reaches: number; jaws: number; farHeld: boolean };
}

/** The outline of the part `placed`, whose own triangles these are. Null where this build of the core has no such call. */
export function turnedOutlineOf(wasm: object, triangles: Float32Array, placed: PlacedModel, project: Project): TurnedOutline | null {
  const call = (wasm as Record<string, unknown>).turnedOutline;
  if (typeof call !== "function") return null;
  return JSON.parse((call as (...args: unknown[]) => string)(triangles, JSON.stringify(placed), JSON.stringify(project)));
}
