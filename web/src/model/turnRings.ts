// The turns and the clicks of the parts in 3D: a few sums of turning about a point, the radius of the rings of the Rotate mode, and
// what a press on the view does. Free of the window and of three.js, so that it can be tested.
//
// The stock's axes are as everywhere: X to the right, Y away, Z up.

import { faceAction, type Aim, type PickedBy } from "./pickFace";

export type Axis = "x" | "y" | "z";
export type V3 = [number, number, number];
/** A turn as x, y, z, w. */
export type Quat = [number, number, number, number];

const UNIT: Record<Axis, V3> = { x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] };

/** The axis as a unit vector. */
export const axisVector = (axis: Axis): V3 => [...UNIT[axis]];

const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

/** `v` turned by the quaternion `q` (a unit one). */
export function rotated(q: Quat, v: V3): V3 {
  const [x, y, z, w] = q;
  // v + 2w(u × v) + 2u × (u × v), u being the vector part.
  const u: V3 = [x, y, z];
  const a = cross(u, v);
  const b = cross(u, a);
  return [v[0] + 2 * (w * a[0] + b[0]), v[1] + 2 * (w * a[1] + b[1]), v[2] + 2 * (w * a[2] + b[2])];
}

/** The radius of the rings: a little beyond the part's farthest corner from its middle, so that the part is inside them. */
export function ringRadius(half: V3): number {
  return Math.max(Math.hypot(...half) * 1.1, Math.max(...half) * 1.25, 1e-3);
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
