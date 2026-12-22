// The flat drawing shown as the material lies, for a side after a turn: one transform of the whole picture, so that everything drawn on
// the stage is where it lies on the machine seen from above. A way of looking only: the project's numbers stay in the drawing's own
// frame, and a place pointed at is taken back through the inverse. The picture's frame is millimetres with Y down from the material's
// back edge as it first lay, the same as the drawing's viewBox. Free of the window, so that it can be tested.

import type { Design, Step, StepSide } from "../core/types";
import { isByHand } from "../state/model";
import { originPoint, type Origin } from "../state/origin";
import { onBoard } from "../state/tabPlaces";
import { FIRST_LIE, mirrorsPlan, pointLying, sameLie, sizeLying, standing, swapsAxes, upOf, type Rot } from "./lie";
import { lieOf } from "./lying";
import { alongOf, stretchPoints } from "./stretch";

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

/** Which side's lie the flat drawing is of, and can be shown by. */
export interface DrawnSide {
  side: number;
  lie: Rot | null;
}

/**
 * The side and lie the flat drawing is shown by. A step open that is not done by hand says it by its own side, as the sides have it:
 * also in a list whose turns only spin the material, where no side brings another face up and `fallback`, what is picked for, stays the
 * first view. With no such step, or one the sides do not know yet, `fallback`.
 */
export function drawnSide(sides: readonly StepSide[], steps: readonly Step[], activeStepId: string | null, fallback: DrawnSide): DrawnSide {
  const open = steps.find((step) => step.id === activeStepId);
  if (!open || isByHand(open.task)) return fallback;
  const known = sides.find((side) => side.stepId === open.id);
  if (!known) return fallback;
  const lie = lieOf(known.rotation);
  // As the view reads a side (`pickView`): a rotation that does not have the face up that the side says is not shown.
  const fits = lie !== null && (known.face === "top" || known.face === "bottom" ? standing(lie) : upOf(lie) === known.face);
  return fits ? { side: known.side, lie } : { side: 1, lie: null };
}

/** The box round every shape of `ids`, a part's among them, as drawn: x and y from the material's lower left corner, Y up, mm. */
export function pickedPlace(design: Design, ids: readonly number[]): { x: number; y: number; width: number; height: number } | null {
  const chosen = new Set(ids);
  const points = design.regions
    .filter((region) => chosen.has(region.id))
    .flatMap((region) => {
      // A bevel along part of its rim is its stretch only, as it is drawn.
      const along = alongOf(region.feature);
      return (along ? stretchPoints(region.outer, along) : region.outer).map((point) => onBoard(design, region, point));
    });
  if (points.length === 0) return null;
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const [x, y] = [Math.min(...xs), Math.min(...ys)];
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

/** Where the work origin is in the picture: the files count from the corner of the material as it lies (`lie` null: as drawn). */
export function originMark(origin: Origin, lie: Rot | null, size: PlanSize): Point {
  const [width, depth] = lie ? lyingPlan(lie, size) : size;
  const [x, y] = originPoint(origin, width, depth, 0);
  return [x, depth - y];
}

/**
 * Where the side view's label stands: always at `from`, the end the side view starts from, beside the line and over it towards `to`,
 * so that it is on the material however the line comes to lie. `at` is in the drawing's own picture, the offset in pixels as seen.
 */
export function cutLabel(m: Matrix | null, from: Point, to: Point, pixel: number): { at: Point; anchor: "start" | "end" } {
  const [s, t] = [applied(m, from), applied(m, to)];
  const leftward = t[0] < s[0];
  const upward = t[1] < s[1];
  return { at: unlaid(m, [s[0] + (leftward ? -4 : 4) * pixel, s[1] + (upward ? -4 : 14) * pixel]), anchor: leftward ? "end" : "start" };
}

/** A zoom and the frame of the picture it was made in: as drawn "", as it lies the transform. */
export interface KeptZoom<V> {
  view: V;
  frame: string;
}

/**
 * The zoom that holds for the frame the picture is in now. One made in another frame is not shown there, and is still kept for the way
 * back, as from the 3D view or from Edit.
 */
export const zoomIn = <V>(kept: KeptZoom<V> | null, frame: string): V | null => (kept && kept.frame === frame ? kept.view : null);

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
