// A placed model's outline as the drawing shows it. Free of the window, the
// reader and the core, so that it can be tested.

import type { PlacedModel, Ring } from "../core/types";

/** One piece of a part's outline from above: an outer ring, and the ways right through it. */
export interface Outline {
  outer: Ring;
  holes: Ring[];
}

/**
 * What a part's outline depends on, but for where the part lies: the model, the body, which side is up and how far it is turned. The
 * outline is worked out once for these and moved to where the part is, so that moving a part costs nothing.
 */
export function outlineKey(model: PlacedModel): string {
  return [model.fingerprint, model.body ?? "all", model.up, model.turn ?? 0].join("|");
}

/** The model as it would lie with the corner of its box on the stock's corner: what its outline is worked out for. */
export function atCorner(model: PlacedModel): PlacedModel {
  const { lift: _lift, ...rest } = model;
  return { ...rest, at: [0, 0] };
}

/**
 * The outline as a path of the drawing, which is in millimetres with Y down: `outlines` are those of the part at the stock's corner,
 * `at` where the part lies, `height` the stock's height. To be filled by the even-odd rule, so that the ways through show.
 */
export function outlinePath(outlines: Outline[], at: readonly [number, number], height: number): string {
  const ring = (points: Ring) => points.map(([x, y], i) => `${i === 0 ? "M" : "L"}${(x + at[0]).toFixed(3)} ${(height - y - at[1]).toFixed(3)}`).join("") + "Z";
  return outlines.map((piece) => ring(piece.outer) + piece.holes.map(ring).join("")).join("");
}

/** A box given in the stock's millimetres, x0, y0, x1, y1, as a path of the drawing. */
export function boxPath([x0, y0, x1, y1]: readonly [number, number, number, number], height: number): string {
  return `M${x0.toFixed(3)} ${(height - y0).toFixed(3)}L${x1.toFixed(3)} ${(height - y0).toFixed(3)}L${x1.toFixed(3)} ${(height - y1).toFixed(3)}L${x0.toFixed(3)} ${(height - y1).toFixed(3)}Z`;
}
