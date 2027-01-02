// Which of the drawing's modes is on, one at a time, and what every mode's pointer work shares: the drag that is held and the
// clicks a mode has taken as its own. What a mode shows and does is in `components/modes/`; what is of one mode alone is in that
// mode's own state, told here when the mode comes and goes. Free of the window.

import { useSyncExternalStore } from "react";
import type { Spot } from "../model/turnAngles";
import type { V3 } from "../model/turnRings";

export type ModeName = "rotate" | "scale" | "move" | "cuboid" | "cylinder";
export type EditMode = ModeName | null;

let mode: EditMode = null;
const listeners = new Set<() => void>();
const changes = new Set<(was: EditMode, now: EditMode) => void>();

export const editMode = (): EditMode => mode;

export function subscribeEditMode(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export const useEditMode = (): EditMode => useSyncExternalStore(subscribeEditMode, editMode, editMode);

/** For a mode's state: told of each change of mode, before those who only read which mode is on. */
export function whenModeChanges(told: (was: EditMode, now: EditMode) => void): void {
  changes.add(told);
}

/** Turns `next` on, or with null the mode that is on off. A drag still held is put back first, while its mode is still on. */
export function setEditMode(next: EditMode): void {
  if (next === mode) return;
  held?.();
  const was = mode;
  mode = next;
  changes.forEach((told) => told(was, next));
  listeners.forEach((listener) => listener());
}

/** Turns `name` off where it is the mode that is on. */
export function endMode(name: ModeName): void {
  if (mode === name) setEditMode(null);
}

let forProject: string | null = null;
const projects = new Set<() => void>();

/** For a mode's state: told when another project is opened. */
export function whenProjectChanges(told: () => void): void {
  projects.add(told);
}

/** Another project opened ends any mode. The first call only notes the project. */
export function modeForProject(id: string): void {
  if (forProject !== null && forProject !== id) {
    setEditMode(null);
    projects.forEach((told) => told());
  }
  forProject = id;
}

let held: (() => void) | null = null;

/** A drag under way: `cancel` puts it back. Gives back what says the drag is over. */
export function holdDrag(cancel: () => void): () => void {
  held = cancel;
  return () => {
    if (held === cancel) held = null;
  };
}

export const dragHeld = (): boolean => held !== null;

/** Forgets the drag held without putting it back, for the tests. */
export function dropDrag(): void {
  held = null;
}

/** A key pressed while a handle is held: Escape puts the drag back, as it does any drag of the drawing, and goes no further, so
 * that the selection and the mode stay. */
export const dragKey = (cancel: () => void) => (event: { key: string; preventDefault: () => void; stopImmediatePropagation: () => void }): void => {
  if (event.key !== "Escape") return;
  event.preventDefault();
  event.stopImmediatePropagation();
  cancel();
};

const taken = new WeakSet<object>();

/** A pointer event a mode has taken as its own, such as the click that picks a face to sit on: it is no click for the view. */
export const takeClick = (event: object): void => void taken.add(event);
export const tookClick = (event: object): boolean => taken.has(event);

/** A drag of a mode's handle, as the drawing and the 3D view move it. */
export interface HandleDrag {
  move(pointer: [number, number], keys: { shift?: boolean; ctrl?: boolean }): void;
  release(): void;
  cancel(): void;
}

/** A view's sums: from a point of the stock to where a pointer sees it, and from a pointer to the line of sight through the stock.
 * A pointer is in the view's own measure: the picture's millimetres in the flat drawing, pixels of the canvas in 3D. */
export interface Sight {
  project(point: V3): Spot;
  ray(pointer: Spot): { origin: V3; direction: V3 };
}

/** A drag of what is selected, as it begins: what is selected, where it was pressed, and the sums of the view it was pressed in. */
export interface BodyDrag {
  /** The drawn shapes selected, by id, and the parts, by their model's. */
  shapes: number[];
  parts: number[];
  pointer: Spot;
  sight: Sight;
}
