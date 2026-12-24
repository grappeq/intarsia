// What the Scale mode keeps, which the toolbar, the drawing and the 3D view all read: whether the proportions are kept, the size
// that 100 % is, and the stretch that is being shown before it is made. Which mode is on is `editMode.ts`'s.

import { useSyncExternalStore } from "react";
import type { DesignRegion } from "../core/types";
import { onlyStretched } from "../model/onlyStretched";
import type { Box, HandleId, Pair, Place } from "../model/scaleSums";
import { editMode, whenModeChanges, whenProjectChanges } from "./editMode";

/** A stretch shown and not yet made: a handle is dragged. */
export interface ScalePreview {
  shapes: readonly number[];
  /** The frame as the drag began. */
  box: Box;
  anchor: Pair;
  fx: number;
  fy: number;
  handle: HandleId;
  /** Where the handle dragged lies, which it keeps meanwhile. */
  place: Place;
  label: string;
}

export interface ScaleState {
  /** The chain is closed: the proportions are kept. */
  linked: boolean;
  preview: ScalePreview | null;
  /** Counts the typed numbers, so that a field then shows what holds. */
  revision: number;
}

let state: ScaleState = { linked: true, preview: null, revision: 0 };
const listeners = new Set<() => void>();

export const scaleState = (): ScaleState => state;

export function subscribeScale(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

function set(change: Partial<ScaleState>): void {
  state = { ...state, ...change };
  listeners.forEach((listener) => listener());
}

export const useScaleState = (): ScaleState => useSyncExternalStore(subscribeScale, scaleState, scaleState);

export const setLinked = (linked: boolean): void => set({ linked });

export const typedIn = (): void => set({ revision: state.revision + 1 });

/** Nothing is shown with the mode off. */
export const setScalePreview = (preview: ScalePreview): void => {
  if (editMode() === "scale") set({ preview });
};

export const endScalePreview = (): void => {
  if (state.preview) set({ preview: null });
};

// The size 100 % is: that of the selection when the mode was turned on, or when the selection or the shapes themselves last changed.
// Moved or scaled, they are the same shapes; turned or mirrored, or an undo of it, they are others, and start from how they are.

let base: { key: string; size: Pair; shapes: readonly DesignRegion[] } | null = null;

const ringsOf = (shapes: readonly DesignRegion[]) => shapes.flatMap((shape) => [shape.outer, ...shape.holes]);

export function forgetBase(): void {
  base = null;
}

/** The starting size of the selection `key`, which is `shapes` and `size` now. */
export function baseFor(key: string, size: Pair, shapes: readonly DesignRegion[]): Pair {
  const same = base?.key === key && (base.shapes.every((shape, i) => shape === shapes[i]) || onlyStretched(ringsOf(base.shapes), ringsOf(shapes)));
  if (!base || !same) base = { key, size, shapes };
  return base.size;
}

whenModeChanges((was, now) => {
  if (was !== "scale" && now !== "scale") return;
  forgetBase();
  endScalePreview();
});

whenProjectChanges(() => {
  forgetBase();
  set({ linked: true, preview: null });
});
