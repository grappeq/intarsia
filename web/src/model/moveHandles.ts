// Where the round handles of the Move mode lie, in a view: each on a line from the reference point along its axis, outwards from the
// selection's box, within what is seen and clear of what floats over the view and of the other handles. Free of the window.

import { AXES, UNITS } from "./moveSums";
import type { Rect } from "./rect";
import type { Spot } from "./turnAngles";
import type { Axis, V3 } from "./turnRings";

/** How far beyond the box a handle is tried, px of the screen. */
const OUT = [60, 44, 30];
/** The nearest to the reference point a handle is drawn, the least room at the view's edge, round what floats over it and between
 * two handles, px. */
const LEAST = 30;
const EDGE = 16;
const CLEAR = 15;
const APART = 28;
/** An axis seen nearer to end on than this, as the cosine of the angle to the eye, has no handle. */
const END_ON = 0.965;

/** Which way from the reference point a handle lies, and how far beyond the box, px: less than nothing over the box. */
export interface HandleSide {
  d: 1 | -1;
  out: number;
}

export interface MoveHandle extends HandleSide {
  axis: Axis;
  /** Its middle, in the material and in the view. */
  at: V3;
  spot: Spot;
  /** The way it points from the reference point, in the view, a unit long. */
  way: Spot;
}

export interface HandleView {
  /** The reference point. */
  ref: V3;
  /** The box's size along each axis, and the reference point's share of it. */
  size: V3;
  share: V3;
  /** A part is in the selection: it has a height. */
  tall: boolean;
  /** The unit way from the reference point to the eye. */
  toEye: V3;
  project(point: V3): Spot;
  /** How much of the view a millimetre that faces the eye takes, and how much one pixel of the screen is, both in the view's measure. */
  scale: number;
  unit: number;
  inside: Rect;
  blocked: readonly Rect[];
  /** The one handle that is held, on the side it was on: it alone is shown. */
  held?: HandleSide & { axis: Axis };
}

export function moveHandles(view: HandleView): MoveHandle[] {
  const { ref, size, share, tall, toEye, project, scale, unit, inside, blocked, held } = view;
  const list: MoveHandle[] = [];
  const from = project(ref);
  const place = (axis: Axis, i: number, { d, out }: HandleSide): MoveHandle => {
    const along = UNITS[axis];
    const point = (mm: number): V3 => [ref[0] + d * mm * along[0], ref[1] + d * mm * along[1], ref[2] + d * mm * along[2]];
    let go = size[i] * (d > 0 ? 1 - share[i] : share[i]) + (out * unit) / scale;
    let at = point(go);
    let spot = project(at);
    const length = Math.hypot(spot[0] - from[0], spot[1] - from[1]);
    // Foreshortened onto the dot, it is pushed out.
    if (length < LEAST * unit && length > 1e-9) {
      go *= (LEAST * unit) / length;
      at = point(go);
      spot = project(at);
    }
    const next = project(point(1));
    const w = Math.hypot(next[0] - from[0], next[1] - from[1]) || 1;
    return { axis, d, out, at, spot, way: [(next[0] - from[0]) / w, (next[1] - from[1]) / w] };
  };
  const covered = ([x, y]: Spot) =>
    !(x >= inside[0] + EDGE * unit && x <= inside[2] - EDGE * unit && y >= inside[1] + EDGE * unit && y <= inside[3] - EDGE * unit) ||
    blocked.some(([x0, y0, x1, y1]) => x > x0 - CLEAR * unit && x < x1 + CLEAR * unit && y > y0 - CLEAR * unit && y < y1 + CLEAR * unit);
  AXES.forEach((axis, i) => {
    if ((axis === "z" && !tall) || (held && held.axis !== axis)) return;
    if (Math.abs(toEye[0] * UNITS[axis][0] + toEye[1] * UNITS[axis][1] + toEye[2] * UNITS[axis][2]) > END_ON) return;
    if (held) return void list.push(place(axis, i, held));
    // To the left or the bottom where the reference point is there, else to the right or the top; up first.
    const first = axis === "z" || share[i] > 0 ? 1 : -1;
    const ways = [first, -first] as (1 | -1)[];
    // Where there is no room beyond the box on either side, it comes in along its line, over the box.
    const inwards = (d: 1 | -1): HandleSide[] => {
      const reach = (size[i] * (d > 0 ? 1 - share[i] : share[i]) * scale) / unit;
      const step = Math.max(10, reach / 60);
      const outs: HandleSide[] = [];
      for (let out = OUT[2] - step; reach + out >= LEAST; out -= step) outs.push({ d, out });
      return outs;
    };
    const free = [...ways.flatMap((d) => OUT.map((out) => ({ d, out }))), ...ways.flatMap(inwards)];
    let best: MoveHandle | null = null;
    for (const side of free) {
      const handle = place(axis, i, side);
      if (covered(handle.spot) || list.some((other) => Math.hypot(other.spot[0] - handle.spot[0], other.spot[1] - handle.spot[1]) <= APART * unit)) continue;
      best = handle;
      break;
    }
    list.push(best ?? place(axis, i, { d: first as 1 | -1, out: OUT[0] }));
  });
  return list;
}
