// The rings drawn round a part in 3D, to turn it by, and the clicks on the part itself. Free of the window and of three.js, so that
// it can be tested; the 3D view only draws what is worked out here.
//
// The stock's axes are as everywhere: X to the right, Y away, Z up. A turn of sign 1 is the right-handed quarter turn about the axis
// (`quarterAbout`): about X the top goes to the front, about Y the top goes to the right, about Z the front goes to the right.

import type { Design, PlacedModel } from "../core/types";
import { partBox, partTurnedInPlace, turnSelection, type ZRef } from "../state/arrangeParts";
import type { Shown } from "./shown";
import { faceAction, type Aim, type PickedBy } from "./pickFace";

export type Axis = "x" | "y" | "z";
export type V3 = [number, number, number];
/** A turn as x, y, z, w. */
export type Quat = [number, number, number, number];

export const AXES: readonly Axis[] = ["x", "y", "z"];
const UNIT: Record<Axis, V3> = { x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] };

/** The axis as a unit vector. */
export const axisVector = (axis: Axis): V3 => [...UNIT[axis]];

const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (v: V3): V3 => {
  const n = Math.hypot(...v) || 1;
  return [v[0] / n, v[1] / n, v[2] / n];
};

/** The words of the toolbar's button for a quarter turn, which the rings say on hover as well. */
export function turnLabel(axis: Axis, sign: 1 | -1): string {
  if (axis === "z") return `Turn a quarter about Z: ${sign === 1 ? "anticlockwise" : "clockwise"} seen from above`;
  const way = axis === "x" ? (sign === 1 ? "the front" : "the back") : sign === 1 ? "the right" : "the left";
  return `Turn a quarter about ${axis.toUpperCase()}: the top goes to ${way}`;
}

/** The way a point `r` of a ring about `axis` moves when it is turned with `sign`: sign · (axis × r), of length 1. */
export function ringTangent(axis: Axis, sign: 1 | -1, r: V3): V3 {
  const t = cross(UNIT[axis], r);
  return unit([t[0] * sign, t[1] * sign, t[2] * sign]);
}

/** `v` turned by the quaternion `q` (a unit one). */
export function rotated(q: Quat, v: V3): V3 {
  const [x, y, z, w] = q;
  // v + 2w(u × v) + 2u × (u × v), u being the vector part.
  const u: V3 = [x, y, z];
  const a = cross(u, v);
  const b = cross(u, a);
  return [v[0] + 2 * (w * a[0] + b[0]), v[1] + 2 * (w * a[1] + b[1]), v[2] + 2 * (w * a[2] + b[2])];
}

/** The way a ring's point lies from the middle of its ring, as seen from the camera that is first set: in front of the part and above. */
export const FIRST_VIEW: V3 = [0, -0.77, 0.64];

/** How far along the ring, each way from the point that faces the camera, the two arrows lie. */
export const SPREAD_DEGREES = 25;

/**
 * The two arrows of a ring about `axis`: one for each sign, on the ring at a point near the one that faces `view`, so that the
 * pair is in sight, and lying along the ring the way that sign moves its points. `point` is the unit vector from the ring's middle.
 */
export function handleSpots(axis: Axis, view: V3 = FIRST_VIEW): { sign: 1 | -1; point: V3; tangent: V3 }[] {
  const a = UNIT[axis];
  // The view with what lies along the axis taken out: where in the ring's plane it faces. Looking along the axis, any point will do.
  const along = view[0] * a[0] + view[1] * a[1] + view[2] * a[2];
  let base = unit([view[0] - along * a[0], view[1] - along * a[1], view[2] - along * a[2]]);
  if (Math.hypot(view[0] - along * a[0], view[1] - along * a[1], view[2] - along * a[2]) < 1e-6) base = axis === "z" ? [0, -1, 0] : axis === "y" ? [1, 0, 0] : [0, -1, 0];
  const half = (SPREAD_DEGREES * Math.PI) / 360;
  return ([1, -1] as const).map((sign) => {
    // Each arrow is put on from the middle, further on the way it points: the two point away from each other.
    const q: Quat = [a[0] * Math.sin(half * sign), a[1] * Math.sin(half * sign), a[2] * Math.sin(half * sign), Math.cos(half * sign)];
    const point = unit(rotated(q, base));
    return { sign, point, tangent: ringTangent(axis, sign, point) };
  });
}

/** The box a part's triangles fill as it lies: its middle, and half of each of its sizes. */
export function boxOfPart(part: Pick<Shown, "triangles" | "at">): { centre: V3; half: V3 } {
  const low: V3 = [Infinity, Infinity, Infinity];
  const high: V3 = [-Infinity, -Infinity, -Infinity];
  const { triangles, at } = part;
  for (let i = 0; i + 2 < triangles.length; i += 3) {
    for (let k = 0; k < 3; k++) {
      const value = triangles[i + k] + at[k];
      if (value < low[k]) low[k] = value;
      if (value > high[k]) high[k] = value;
    }
  }
  if (low[0] === Infinity) return { centre: [at[0], at[1], at[2]], half: [0, 0, 0] };
  return { centre: [0, 1, 2].map((k) => (low[k] + high[k]) / 2) as V3, half: [0, 1, 2].map((k) => (high[k] - low[k]) / 2) as V3 };
}

/** The radius of the rings: a little beyond the part's farthest corner from its middle, so that the part is inside them. */
export function ringRadius(half: V3): number {
  return Math.max(Math.hypot(...half) * 1.1, Math.max(...half) * 1.25, 1e-3);
}

/** How long the turn takes to be seen, ms. */
export const TURN_MS = 350;

/** How much of the quarter has been turned at `t` of the way through, 0 to 1: gentle at both ends. */
export function easedQuarter(t: number): number {
  const x = Math.min(1, Math.max(0, Number.isFinite(t) ? t : 0));
  return x * x * (3 - 2 * x);
}

/** The turn a part has at `t` of the way through a quarter turn about `axis`, `sign` as the toolbar has it. */
export function quarterAt(axis: Axis, sign: 1 | -1, t: number): Quat {
  const angle = (sign * Math.PI * easedQuarter(t)) / 2;
  const a = UNIT[axis];
  const s = Math.sin(angle / 2);
  return [a[0] * s, a[1] * s, a[2] * s, Math.cos(angle / 2)];
}

/** Where a point lies once it is turned by `q` about `centre`. */
export function turnedAbout(q: Quat, centre: V3, point: V3): V3 {
  const r = rotated(q, [point[0] - centre[0], point[1] - centre[1], point[2] - centre[2]]);
  return [centre[0] + r[0], centre[1] + r[1], centre[2] + r[2]];
}

/** How far the pointer may go between pressing and letting go, px, for it to be a click and not a drag of the view. */
export const CLICK_PX = 4;

/** Whether a press and its release are one click: the pointer stayed where it was. */
export function isClick(down: { x: number; y: number }, up: { x: number; y: number }): boolean {
  return Math.hypot(up.x - down.x, up.y - down.y) < CLICK_PX;
}

/** What a click on the view of the parts does to the selection. */
export type PickAction = { type: "clickPart"; id: number; add: boolean } | { type: "setSelection"; ids: number[] } | PickedBy;

/**
 * What a click does, or null for nothing. `hit` is the part under the pointer, or null; a click that was a drag of the view does
 * nothing. While the drawing is edited a click on a part that can be selected selects it, or with Shift, Ctrl or Meta (`add` or
 * `take`) adds it to the selection or takes it away; a click on nothing, or on the stock, clears the selection, but not with one of
 * those keys, so that a slip does not lose it. While shapes are picked a part is not selected: what the face under the pointer is
 * picked as is clicked, `face` (see `faceAction`), on a part that can be picked.
 */
export function pickAction(click: {
  moved: boolean;
  hit: number | null;
  add: boolean;
  take?: boolean;
  editing: boolean;
  pickable: (id: number) => boolean;
  face?: { aim: Aim | null; picked: boolean; stepOpen: boolean; outline?: number };
}): PickAction | null {
  if (click.moved) return null;
  const take = click.take ?? false;
  if (!click.editing) {
    if (!click.face || (click.hit !== null && !click.pickable(click.hit))) return null;
    return faceAction({ ...click.face, onPart: click.hit !== null, add: click.add, take });
  }
  if (click.hit === null) return click.add || take ? null : { type: "setSelection", ids: [] };
  return click.pickable(click.hit) ? { type: "clickPart", id: click.hit, add: click.add || take } : null;
}

/** Why a ring cannot be turned, or null: Z follows its own rule, X and Y are greyed as the toolbar's buttons are. */
export function ringOff(axis: Axis, greyXY: string | null): string | null {
  return axis === "z" ? null : greyXY;
}

/** The box round a placed part in 3D as it lies: its middle and half of each size, z up from the stock's bottom. */
export function partBox3(model: PlacedModel): { centre: V3; half: V3 } {
  const [x0, y0, x1, y1] = partBox(model);
  const lift = model.lift ?? 0;
  return { centre: [(x0 + x1) / 2, (y0 + y1) / 2, lift + model.size[2] / 2], half: [(x1 - x0) / 2, (y1 - y0) / 2, model.size[2] / 2] };
}

/**
 * The part as the real turn leaves it, worked out by the same functions as the toolbar's: X and Y by `partTurnedInPlace`, Z by
 * `turnSelection` for the part alone. Undefined for a part that is not in the drawing.
 */
export function partAfterTurn(design: Design, id: number, axis: Axis, sign: 1 | -1, anchor: readonly [number, number], zRef: ZRef): PlacedModel | undefined {
  const model = (design.models ?? []).find((one) => one.id === id);
  if (!model) return undefined;
  if (axis !== "z") return partTurnedInPlace(model, axis, sign, anchor, zRef);
  return (turnSelection(design, [], [id], sign * 90, anchor).models ?? []).find((one) => one.id === id);
}

/**
 * Where a part's mesh lies `t` of the way through the swing: turned about the middle of its box as it was, and carried from there to
 * the middle of its box as the real turn leaves it, so that it ends where the rebuilt part stands. `corner` is where the mesh's
 * origin lies at rest.
 */
export function swingPose(axis: Axis, sign: 1 | -1, from: V3, to: V3, corner: V3, t: number): { quaternion: Quat; position: V3 } {
  const quaternion = quarterAt(axis, sign, t);
  const turned = turnedAbout(quaternion, from, corner);
  const e = easedQuarter(t);
  return { quaternion, position: [turned[0] + (to[0] - from[0]) * e, turned[1] + (to[1] - from[1]) * e, turned[2] + (to[2] - from[2]) * e] };
}

/**
 * Follows the pointers on the view, so that a click is one pointer pressed and let go where it was, and a second pointer (a pinch)
 * or a cancelled one is never a click. `up` says whether the press that ends was a click, with how far it went.
 */
export function pressTracker() {
  const active = new Set<number>();
  let press: { id: number; x: number; y: number } | null = null;
  return {
    down(id: number, x: number, y: number, button: number): void {
      active.add(id);
      // A second pointer spoils what began: it is never a click, even when the first is let go alone.
      press = active.size === 1 && button === 0 ? { id, x, y } : null;
    },
    up(id: number, x: number, y: number): { moved: boolean } | null {
      active.delete(id);
      const from = press;
      if (!from || from.id !== id) return null;
      press = null;
      return { moved: !isClick(from, { x, y }) };
    },
    cancel(id: number): void {
      active.delete(id);
      press = null;
    },
  };
}
