// The flat drawing shown as the material lies, for a side after a turn: one transform of the whole picture, so that everything drawn on
// the stage is where it lies on the machine seen from above. A way of looking only: the project's numbers stay in the drawing's own
// frame, and a place pointed at is taken back through the inverse. The picture's frame is millimetres with Y down from the material's
// back edge as it first lay, the same as the drawing's viewBox. Free of the window, so that it can be tested.

import { FIRST_LIE, mirrorsPlan, pointLying, sameLie, sizeLying, standing, swapsAxes, type Rot } from "./lie";

/** An SVG matrix: x' = a x + c y + e, y' = b x + d y + f. */
export type Matrix = readonly [a: number, b: number, c: number, d: number, e: number, f: number];

type Point = [number, number];

/** A box in the picture: left, top, right, bottom. */
export type PictureBox = [number, number, number, number];

/** How large the material is seen from above: width and depth, mm. */
export type PlanSize = readonly [width: number, depth: number];

/** Whether the drawing can be shown as it lies: a flat face up, and not as it first lay. */
export const offersAsLies = (lie: Rot | null): lie is Rot => lie !== null && standing(lie) && !sameLie(lie, FIRST_LIE);

/** Width and depth of the material as it lies, from its width and depth as it first lay, for a lie with a flat face up. */
export function lyingPlan(lie: Rot, [width, depth]: PlanSize): [number, number] {
  const [w, d] = sizeLying(lie, [width, depth, 0]);
  return [w, d];
}

/** The transform from the picture of the material as it first lay to the picture of it as it lies as `lie`, a flat face up. */
export function asLiesMatrix(lie: Rot, size: PlanSize): Matrix {
  const depth = size[1];
  const lyingDepth = lyingPlan(lie, size)[1];
  const at = (x: number, y: number): Point => {
    const [X, Y] = pointLying(lie, [size[0], depth, 0], [x, depth - y, 0]);
    return [X, lyingDepth - Y];
  };
  const [o, x, y] = [at(0, 0), at(1, 0), at(0, 1)];
  // The linear part is whole: rounded, so that no trace of the material's size is left in it.
  return [Math.round(x[0] - o[0]) + 0, Math.round(x[1] - o[1]) + 0, Math.round(y[0] - o[0]) + 0, Math.round(y[1] - o[1]) + 0, o[0] + 0, o[1] + 0];
}

/** Where the point `p` of the picture goes by `m`; itself with none. */
export function applied(m: Matrix | null, p: readonly [number, number]): Point {
  if (!m) return [p[0], p[1]];
  const [a, b, c, d, e, f] = m;
  return [a * p[0] + c * p[1] + e, b * p[0] + d * p[1] + f];
}

/** The inverse of a matrix of `asLiesMatrix`, whose linear part turns or mirrors only, so that its inverse is its transpose. */
export function inverted([a, b, c, d, e, f]: Matrix): Matrix {
  return [a, c, b, d, -(a * e + b * f) + 0, -(c * e + d * f) + 0];
}

/** Where a point of the picture as it lies is in the drawing's own picture; itself with none. */
export const unlaid = (m: Matrix | null, p: readonly [number, number]): Point => applied(m && inverted(m), p);

/** A box of the picture as it lies by `m`: again left, top, right, bottom. */
export function laidRect(m: Matrix | null, [x0, y0, x1, y1]: PictureBox): PictureBox {
  const [p, q] = [applied(m, [x0, y0]), applied(m, [x1, y1])];
  return [Math.min(p[0], q[0]), Math.min(p[1], q[1]), Math.max(p[0], q[0]), Math.max(p[1], q[1])];
}

export const svgMatrix = (m: Matrix): string => `matrix(${m.join(" ")})`;

/**
 * The transform of a text or a glyph drawn inside the picture's transform that keeps it upright and the right way round about its own
 * anchor `p`: only its place moves. None as drawn.
 */
export function upright(m: Matrix | null, p: readonly [number, number]): string | undefined {
  if (!m) return undefined;
  const [a, b, c, d] = m;
  if (a === 1 && b === 0 && c === 0 && d === 1) return undefined;
  // The transpose of the linear part, about `p`.
  return svgMatrix([a, c, b, d, p[0] - (a * p[0] + b * p[1]) + 0, p[1] - (c * p[0] + d * p[1]) + 0]);
}

/** The end of a line of the picture a label stands at: as drawn the first; as it lies the one further left, of two as far the lower. */
export function labelledEnd(m: Matrix | null, from: Point, to: Point): Point {
  if (!m) return from;
  const [p, q] = [applied(m, from), applied(m, to)];
  return q[0] < p[0] || (q[0] === p[0] && q[1] > p[1]) ? to : from;
}

/** A box of the material, x and y from its lower left corner, Y up, as it lies as `lie`. */
export function laidPlace(lie: Rot, size: PlanSize, box: { x: number; y: number; width: number; height: number }) {
  const full: [number, number, number] = [size[0], size[1], 0];
  const p = pointLying(lie, full, [box.x, box.y, 0]);
  const q = pointLying(lie, full, [box.x + box.width, box.y + box.height, 0]);
  return { x: Math.min(p[0], q[0]), y: Math.min(p[1], q[1]), width: Math.abs(q[0] - p[0]), height: Math.abs(q[1] - p[1]) };
}

/** What the lie does to the drawing, for a lie `offersAsLies`. */
export function asLiesWords(lie: Rot): string {
  if (swapsAxes(lie)) return mirrorsPlan(lie) ? "turned over and a quarter round" : "turned a quarter round";
  if (!mirrorsPlan(lie)) return "turned half round";
  return lie[0][0] < 0 ? "left and right are swapped" : "front and back are swapped";
}

/** The note at the foot of the drawing shown as it lies. */
export const asLiesNote = (side: number, lie: Rot): string => `As it lies for side ${side}: ${asLiesWords(lie)}.`;
