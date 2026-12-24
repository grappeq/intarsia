// What the Rotate mode keeps of turning, which the toolbar, the drawing and the 3D view all read: whether a face to sit on is being
// picked, the turn that is being shown before it is made, and what is kept between turns (the point the part turns about, and what
// the angle fields said last). Which mode is on is `editMode.ts`'s. Kept outside any one component, as `turnPoint.ts` is.

import { useSyncExternalStore } from "react";
import type { Angles } from "../model/turnAngles";
import type { Axis, Quat, V3 } from "../model/turnRings";
import { dropDrag, editMode, endMode, setEditMode, whenModeChanges, whenProjectChanges } from "./editMode";

/** A turn shown and not yet made: dragged, swung to, or waiting for the core. */
export interface Preview {
  /** The one part turned by the core's angles, or null for a selection turned about Z. */
  part: number | null;
  parts: readonly number[];
  shapes: readonly number[];
  /** The turn from how things lie now, about `pivot`. */
  turn: Quat;
  pivot: V3;
  /** The ring being dragged, whose others are hidden. Null while a typed angle or a face swings there. */
  axis: Axis | null;
  /** How far the dragged ring has turned, degrees, for its sector and label; 0 for none. */
  degrees: number;
  /** Where on the ring the drag began, degrees from the ring frame's `b`. */
  from: number;
  /** What the angle fields show meanwhile. */
  angles: Angles;
}

export interface RotateState {
  on: boolean;
  /** A face to sit on is being picked in 3D. */
  sitting: boolean;
  preview: Preview | null;
  /** How the last preview ended: "back" puts what was turned where it was, "kept" leaves it, the change having been made. */
  ended: "back" | "kept";
  /** Where on its ring each handle was let go, degrees from the ring frame's `b`. */
  slid: Record<Axis, number>;
  /** The angles typed and not yet made or refused, oldest first: what their fields show meanwhile. */
  asked: readonly Asked[];
  /** How many typed angles of each axis have been made or refused: its field then shows what holds. */
  settled: Record<Axis, number>;
}

/** An angle typed into a field, for what `key` names. */
export interface Asked {
  key: string;
  axis: Axis;
  value: number;
}

const NONE: Record<Axis, number> = { x: 0, y: 0, z: 0 };
const first: RotateState = { on: false, sitting: false, preview: null, ended: "kept", slid: NONE, asked: [], settled: NONE };

let state: RotateState = first;
const listeners = new Set<() => void>();

export const rotateState = (): RotateState => state;

export function subscribeRotate(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

function set(change: Partial<RotateState>): void {
  state = { ...state, ...change };
  listeners.forEach((listener) => listener());
}

export const useRotateState = (): RotateState => useSyncExternalStore(subscribeRotate, rotateState, rotateState);

/** Turns the mode on or off; turned on, it ends whichever other mode was on. */
export function setRotating(on: boolean): void {
  if (on) setEditMode("rotate");
  else endMode("rotate");
}

// Turned on, the point is taken anew and a selection's Z counts from 0. Turned off, no turn is shown any more (a handle still held
// has been let go of as cancelled): one already being made is made all the same.
whenModeChanges((was, now) => {
  if (was !== "rotate" && now !== "rotate") return;
  if (was === "rotate") endPreview("back");
  forgetPivot();
  forgetZ();
  set({ on: editMode() === "rotate", sitting: false, slid: NONE });
});

// A part of another project can have the same id.
whenProjectChanges(() => shown.clear());

export function setSitting(sitting: boolean): void {
  if (sitting !== state.sitting && (state.on || !sitting)) set({ sitting });
}

/** Nothing is shown with the mode off. */
export const setPreview = (preview: Preview): void => {
  if (state.on) set({ preview });
};

export const ask = (asked: Asked): void => set({ asked: [...state.asked, asked] });

/** The oldest angle asked of `axis` has been made or refused. */
export function settle(axis: Axis): void {
  const i = state.asked.findIndex((one) => one.axis === axis);
  const asked = i < 0 ? state.asked : state.asked.filter((_, k) => k !== i);
  set({ asked, settled: { ...state.settled, [axis]: state.settled[axis] + 1 } });
}

/** Forgets what was asked, for the tests. */
export function forgetAsked(): void {
  dropDrag();
  set({ asked: [], settled: NONE });
}

export function endPreview(ended: "back" | "kept"): void {
  if (state.preview) set({ preview: null, ended });
}

/** The handles are put back to where they first lie: the view is looked at from another way. */
export function resetSlid(): void {
  if (state.slid !== NONE) set({ slid: NONE });
}

/** The handle of `axis` was let go `degrees` round its ring from the ring frame's `b`. */
export function slide(axis: Axis, degrees: number): void {
  set({ slid: { ...state.slid, [axis]: degrees % 360 } });
}

// The point things turn about, kept between turns, so that turns there and back end where they began: the point the last turn
// gave back, for as long as what is selected and the reference point are the same (`key`) and nothing else has changed what was
// turned (`stamp`).

let kept: { key: string; stamp: string; about: V3 } | null = null;

export function forgetPivot(): void {
  kept = null;
}

export function keepPivot(key: string, stamp: string, about: V3): void {
  kept = { key, stamp, about };
}

/** The point to turn about now: the one kept where it still holds, else `fresh`. Another `key` drops the one kept. */
export function pivotNow(key: string, stamp: string, fresh: V3): V3 {
  if (kept && kept.key !== key) kept = null;
  return kept && kept.stamp === stamp ? kept.about : fresh;
}

// The angles each part's fields showed last, so that they do not leap to another way of saying the same turn.

const shown = new Map<number, Angles>();

export const shownAngles = (part: number): Angles => shown.get(part) ?? [0, 0, 0];

export function keepAngles(part: number, angles: Angles): void {
  shown.set(part, angles);
}

// How far a selection has been turned about Z since it was made: told by what was turned, so that an undo takes it back.

let zKey = "";
let zNow = 0;
const zOf = new Map<string, number>();

export function forgetZ(): void {
  zKey = "";
  zNow = 0;
  zOf.clear();
}

/** The count for the selection `key` as it lies now (`stamp`). Another selection starts from 0. */
export function zCount(key: string, stamp: string): number {
  if (key !== zKey) {
    forgetZ();
    zKey = key;
  }
  zNow = zOf.get(stamp) ?? zNow;
  return zNow;
}

/** A turn of the selection by `degrees` has taken it from `before` to `after`. */
export function countZ(before: string, after: string, degrees: number): void {
  zOf.set(before, zNow);
  zNow += degrees;
  zOf.set(after, zNow);
}
