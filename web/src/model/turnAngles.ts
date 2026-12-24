// The sums of turning a part by any angle: its X, Y and Z angles, the steps and drags of the rings' handles, where those lie, and
// sitting on a face. Free of the window and of three.js, so that it can be tested.
//
// The angles say the turn from the file's axes to the stock's: about the stock's X, then its Y, then its Z, right-handed, in
// degrees: R = Rz · Ry · Rx. The stock's axes are as in `turnRings.ts`.

import type { Up } from "../core/types";
import { axisVector, rotated, type Axis, type Quat, type V3 } from "./turnRings";

/** The angles about X, Y and Z, degrees. */
export type Angles = [number, number, number];

const RAD = Math.PI / 180;
const INDEX: Record<Axis, 0 | 1 | 2> = { x: 0, y: 1, z: 2 };

const dot = (a: V3, b: V3): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (v: V3): V3 => {
  const n = Math.hypot(...v) || 1;
  return [v[0] / n, v[1] / n, v[2] / n];
};

/** An angle put within a half turn of 0: more than -180, up to 180. */
export function wrapped(degrees: number): number {
  const a = ((((degrees + 180) % 360) + 360) % 360) - 180;
  return a <= -180 + 1e-9 ? 180 : a;
}

/** An angle as a field shows it: wrapped, to a hundredth of a degree, and never -0. */
export function tidyAngle(degrees: number): number {
  const a = Math.round(wrapped(degrees) * 100) / 100;
  return a <= -180 ? 180 : a + 0;
}

const tidied = (a: Angles): Angles => [tidyAngle(a[0]), tidyAngle(a[1]), tidyAngle(a[2])];

/** The turn `second` after the turn `first`, both about the stock's axes. */
export function turnedBy(first: Quat, second: Quat): Quat {
  const [ax, ay, az, aw] = second;
  const [bx, by, bz, bw] = first;
  return [
    aw * bx + ax * bw + ay * bz - az * by,
    aw * by - ax * bz + ay * bw + az * bx,
    aw * bz + ax * by - ay * bx + az * bw,
    aw * bw - ax * bx - ay * by - az * bz,
  ];
}

/** The turn by `degrees` about one of the stock's axes. */
export function axisTurn(axis: Axis, degrees: number): Quat {
  const [x, y, z] = axisVector(axis);
  const s = Math.sin((degrees * RAD) / 2);
  return [x * s, y * s, z * s, Math.cos((degrees * RAD) / 2)];
}

/** The turn that the angles say: about X, then Y, then Z. */
export function turnOfAngles([x, y, z]: Angles): Quat {
  return turnedBy(turnedBy(axisTurn("x", x), axisTurn("y", y)), axisTurn("z", z));
}

/** How near Y must be to a quarter turn for X and Z to be one turn, degrees: less than half of what a field tells apart. */
const UPRIGHT_DEGREES = 0.005;

/** How near Y is to a quarter turn for the exact angles to take it as one, degrees: the core's `SQUARE`. */
const SQUARE_DEGREES = 1e-6;

/**
 * The angles that say a turn, as a field shows them. Of the ways to say one turn, the one nearest `previous`, so that a field does
 * not leap. With Y a quarter turn either way, only X and Z together are settled: X stays as it was, and Z takes the rest.
 */
export function anglesOfTurn(q: Quat, previous: Angles = [0, 0, 0]): Angles {
  return tidied(said(q, previous, UPRIGHT_DEGREES));
}

/**
 * `anglesOfTurn` not rounded: what a part is turned by. A face is level only where its angles are: rounded to a hundredth of a
 * degree it is not found flat.
 */
export function exactAnglesOfTurn(q: Quat, previous: Angles = [0, 0, 0]): Angles {
  const [x, y, z] = said(q, previous, SQUARE_DEGREES);
  return [wrapped(x), wrapped(y), wrapped(z)];
}

function said(q: Quat, previous: Angles, upright: number): Angles {
  // The turned axes of x and y, and the turned z: the columns of R.
  const i = rotated(q, [1, 0, 0]);
  const j = rotated(q, [0, 1, 0]);
  const k = rotated(q, [0, 0, 1]);
  const level = Math.hypot(i[0], i[1]);
  const y = Math.atan2(-i[2], level) / RAD;
  if (Math.abs(Math.abs(y) - 90) < upright) {
    const x = previous[0];
    const z = y > 0 ? x - Math.atan2(j[0], j[1]) / RAD : Math.atan2(-j[0], j[1]) / RAD - x;
    return [x, y > 0 ? 90 : -90, z];
  }
  const one: Angles = [Math.atan2(j[2], k[2]) / RAD, y, Math.atan2(i[1], i[0]) / RAD];
  const two: Angles = [one[0] + 180, 180 - one[1], one[2] + 180];
  const far = (a: Angles) => a.reduce((sum, v, n) => sum + Math.abs(wrapped(v - previous[n])), 0);
  return far(two) < far(one) - 1e-6 ? two : one;
}

/** The turn that stands each side of a file up, as `Up::stand` has it in the core. */
const STAND: Record<Up, [Axis, number]> = {
  "+z": ["x", 0],
  "-z": ["x", 180],
  "+y": ["x", 90],
  "-y": ["x", -90],
  "+x": ["y", -90],
  "-x": ["y", 90],
};

/** How a part is kept turned: stood by `up`, then tilted about X and about Y, then turned about Z. */
export interface Placing {
  up: Up;
  turn?: number;
  tilt?: [number, number];
}

/** The turn from the file's axes to the stock's that a part's placing says. */
export function turnOfPlacing({ up, turn = 0, tilt = [0, 0] }: Placing): Quat {
  return turnedBy(turnedBy(turnedBy(axisTurn(...STAND[up]), axisTurn("x", tilt[0])), axisTurn("y", tilt[1])), axisTurn("z", turn));
}

/** The angles of a part as it is kept, the nearest to `previous` of the ways to say them. */
export function anglesOfPlacing(part: Placing, previous?: Angles): Angles {
  return anglesOfTurn(turnOfPlacing(part), previous);
}

/** `anglesOfPlacing` not rounded. */
export function exactAnglesOfPlacing(part: Placing, previous?: Angles): Angles {
  return exactAnglesOfTurn(turnOfPlacing(part), previous);
}

/** A drag goes by whole degrees and catches within this much of every 45°; with Shift it goes by steps of 15°. */
export const CATCH_DEGREES = 3;
export const SHIFT_STEP_DEGREES = 15;
/** A handle moved less than this has not turned anything. */
export const STILL_DEGREES = 0.4;

/** Whether a turn about the stock's `axis` changes that axis's field alone: no angle that is applied after it is other than 0. */
function turnsOneField(axis: Axis, [, y, z]: Angles): boolean {
  if (axis === "z") return true;
  return tidyAngle(z) === 0 && (axis === "y" || tidyAngle(y) === 0);
}

/**
 * What a drag comes to, `raw` degrees from where the handle was taken, of a part whose angles were then `was`: the turn about the
 * axis, and the angles after it. The steps are of the axis's own field where the ring changes that one alone, else of the turn
 * itself. Ctrl (or Meta) goes free; Shift goes before it. `last` is what the fields showed a moment ago. `angles` are what the
 * fields show; `exact` what the part is turned to, not rounded, so that give the part's exact angles as `was`.
 */
export function dragStep(axis: Axis, was: Angles, raw: number, keys: { shift?: boolean; ctrl?: boolean } = {}, last: Angles = was): { turn: number; angles: Angles; exact: Angles } {
  const i = INDEX[axis];
  const alone = turnsOneField(axis, was);
  const base = alone ? was[i] : 0;
  let to = base + raw;
  if (keys.shift) to = Math.round(to / SHIFT_STEP_DEGREES) * SHIFT_STEP_DEGREES;
  else if (!keys.ctrl) {
    const eighth = Math.round(to / 45) * 45;
    to = Math.abs(to - eighth) < CATCH_DEGREES ? eighth : Math.round(to);
  }
  const turn = Math.abs(raw) < STILL_DEGREES || to === base ? 0 : to - base;
  if (!turn) return { turn, angles: [...was], exact: [...was] };
  if (!alone) {
    const q = turnedBy(turnOfAngles(was), axisTurn(axis, turn));
    return { turn, angles: anglesOfTurn(q, last), exact: exactAnglesOfTurn(q, last) };
  }
  const angles: Angles = [...was];
  angles[i] = tidyAngle(was[i] + turn);
  const exact: Angles = [...was];
  exact[i] = wrapped(was[i] + turn);
  return { turn, angles, exact };
}

/** The plane of a ring: two unit vectors square to each other and to the axis. Angles on the ring are counted from `b` to `c`. */
export interface RingFrame {
  b: V3;
  c: V3;
}

/** Within this of an axis, the view looks along it: two of the rings are seen as lines. */
const ALONG = 0.97;
const HALF = Math.SQRT1_2;

/**
 * Where the handles lie when the view looks along an axis, from its far end or its near one (`s`). The points nearest the view would
 * then fall on one another: the ring seen face on has its handle on a diagonal, the two seen as lines have theirs apart along them.
 */
const SPOTS_ALONG: Record<Axis, (s: number) => Record<Axis, V3>> = {
  x: (s) => ({ x: [0, -s * HALF, HALF], y: [0.6 * s, 0, 0.8], z: [0.6 * s, 0.8 * s, 0] }),
  y: (s) => ({ x: [0, 0.6 * s, 0.8], y: [s * HALF, 0, HALF], z: [-0.8 * s, 0.6 * s, 0] }),
  z: (s) => ({ x: [0, -0.8, 0.6 * s], y: [0.8, 0, 0.6 * s], z: [-HALF, HALF, 0] }),
};

/** The plane of a ring as the view has it: `b` points to where its handle first lies. `view` is the unit way to the camera. */
export function ringFrame(axis: Axis, view: V3): RingFrame {
  const a = axisVector(axis);
  const along = (["z", "x", "y"] as const).find((one) => Math.abs(dot(view, axisVector(one))) > ALONG);
  let b: V3;
  if (along) b = unit(SPOTS_ALONG[along](Math.sign(dot(view, axisVector(along))))[axis]);
  else {
    const inAxis = dot(view, a);
    b = unit([view[0] - inAxis * a[0], view[1] - inAxis * a[1], view[2] - inAxis * a[2]]);
  }
  return { b, c: cross(a, b) };
}

/** The handle `degrees` round a ring from `b`: the unit vector to it from the ring's middle, and the way a positive turn moves it. */
export function handleAt({ b, c }: RingFrame, degrees: number): { point: V3; tangent: V3 } {
  const cos = Math.cos(degrees * RAD);
  const sin = Math.sin(degrees * RAD);
  return {
    point: [b[0] * cos + c[0] * sin, b[1] * cos + c[1] * sin, b[2] * cos + c[2] * sin],
    tangent: [c[0] * cos - b[0] * sin, c[1] * cos - b[1] * sin, c[2] * cos - b[2] * sin],
  };
}

/** A ring is seen edge on when the sight makes less than this with its plane, as the cosine against its axis. */
const EDGE_ON = 0.3;

/** Whether a ring is seen edge on. `sight` is the unit way from the ring's middle to the camera. */
export function seenEdgeOn(axis: Axis, sight: V3): boolean {
  return Math.abs(dot(sight, axisVector(axis))) < EDGE_ON;
}

/** A point on the screen, px. */
export type Spot = [number, number];

/**
 * The angle in a ring's plane, degrees from `b`, of where the pointer's ray meets that plane; null where it does not, or at the very
 * middle of the ring.
 */
export function ringAngle(ray: { origin: V3; direction: V3 }, axis: Axis, frame: RingFrame, pivot: V3): number | null {
  const a = axisVector(axis);
  const { origin, direction } = ray;
  const slope = dot(direction, a);
  if (Math.abs(slope) < 1e-9) return null;
  const t = dot([pivot[0] - origin[0], pivot[1] - origin[1], pivot[2] - origin[2]], a) / slope;
  if (t < 0) return null;
  const h: V3 = [origin[0] + t * direction[0] - pivot[0], origin[1] + t * direction[1] - pivot[1], origin[2] + t * direction[2] - pivot[2]];
  if (Math.hypot(...h) < 1e-9) return null;
  return Math.atan2(dot(h, frame.c), dot(h, frame.b)) / RAD;
}

/** A handle being dragged. `raw` is how far it has gone, degrees, several turns added up. */
export interface Drag {
  raw: number;
  /** Where the handle was taken on the screen. */
  from: Spot;
  /** Of a ring seen edge on: how far on the screen the handle moves, px, for each radian turned, the way it starts. Else null. */
  perRadian: Spot | null;
  /** Of a ring seen face on: the pointer's last angle in its plane. */
  last: number | null;
}

/**
 * A drag as it begins. `edge` is what `seenEdgeOn` says; `angle` is what `ringAngle` says of the pointer; `perRadian` is where the
 * handle moves to on the screen as it is turned, px for each radian.
 */
export function startDrag(at: { edge: boolean; pointer: Spot; perRadian: Spot; angle: number | null }): Drag {
  return { raw: 0, from: at.pointer, perRadian: at.edge ? at.perRadian : null, last: at.angle };
}

/**
 * The drag with the pointer moved. Seen face on, the handle follows the pointer's angle round the ring, across ±180 and on; seen
 * edge on, it follows how far the pointer has gone along the handle's line on the screen.
 */
export function dragTo(drag: Drag, pointer: Spot, angle: number | null): Drag {
  if (drag.perRadian) {
    const [x, y] = drag.perRadian;
    const length = x * x + y * y;
    if (length < 1e-9) return drag;
    return { ...drag, raw: ((pointer[0] - drag.from[0]) * x + (pointer[1] - drag.from[1]) * y) / length / RAD };
  }
  if (angle === null) return drag;
  if (drag.last === null) return { ...drag, last: angle };
  return { ...drag, raw: drag.raw + wrapped(angle - drag.last), last: angle };
}

/** The shortest turn that takes a face's outward `normal`, as the part lies now, to straight down. */
export function sitTurn(normal: V3): Quat {
  const n = unit(normal);
  const w = 1 - n[2];
  // Straight up: every level axis is as short, so about Y.
  if (w < 1e-10) return [0, 1, 0, 0];
  // n × down, and 1 + n · down.
  const q: Quat = [-n[1], n[0], 0, w];
  const length = Math.hypot(...q);
  return [q[0] / length, q[1] / length, 0, q[3] / length];
}
