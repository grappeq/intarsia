// What the Scale mode keeps, which the toolbar, the drawing and the 3D view all read: whether the proportions are kept, the size
// that 100 % is, the stretch that is being shown before it is made, and of a part the numbers typed and not yet made and why the last
// one was not. Which mode is on is `editMode.ts`'s.

import { useSyncExternalStore } from "react";
import type { DesignRegion, PlacedModel } from "../core/types";
import { onlyStretched } from "../model/onlyStretched";
import { scaleOf } from "../model/scaledPart";
import type { Box, Field, HandleId, Pair, Place } from "../model/scaleSums";
import type { V3 } from "../model/turnRings";
import { editMode, whenModeChanges, whenProjectChanges } from "./editMode";

/** The part that is being scaled, as it was. */
export interface PartHeld {
  id: number;
  /** Its scale, by which it is known to be still as it was. */
  was: number;
  pivot: V3;
  /** How far its bottom was off the stock's, mm. */
  lift: number;
}

/** A stretch shown and not yet made: a handle is dragged, or a part waits for the core. */
export interface ScalePreview {
  shapes: readonly number[];
  /** The one part scaled, in place of shapes. */
  part?: PartHeld;
  /** The frame as the drag began. */
  box: Box;
  anchor: Pair;
  fx: number;
  fy: number;
  /** The handle dragged and where it lies, which it keeps meanwhile; null once it is let go of and while a typed size is made. */
  handle: HandleId | null;
  place: Place | null;
  label: string;
}

/** A size typed for a part and not yet made or refused, for what `key` names, and the scale it comes to. */
export interface AskedSize {
  key: string;
  field: Field;
  scale: number;
}

export interface ScaleState {
  /** The chain is closed: the proportions are kept. */
  linked: boolean;
  preview: ScalePreview | null;
  /** Counts the typed numbers, so that a field then shows what holds. */
  revision: number;
  /** How the last preview of a part ended: "back" puts it where it was, "kept" leaves it, the change having been made. */
  ended: "back" | "kept";
  /** The sizes typed for a part, oldest first: what the fields show meanwhile. */
  asked: readonly AskedSize[];
  /** How many typed sizes of a part each field has had made or refused: it then shows what holds. */
  settled: Record<Field, number>;
  /** Why the last scaling of what `key` names was not made. */
  fault: { key: string; text: string } | null;
}

const NONE: Record<Field, number> = { w: 0, h: 0, percent: 0 };

let state: ScaleState = { linked: true, preview: null, revision: 0, ended: "kept", asked: [], settled: NONE, fault: null };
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

export const endScalePreview = (ended: "back" | "kept" = "back"): void => {
  if (state.preview) set({ preview: null, ended });
};

/** The preview as `models` lie now: none of a part that has been made another size or taken away since, which is drawn as it is. */
export function previewNow(models: readonly PlacedModel[] | undefined): ScalePreview | null {
  const { preview } = state;
  if (!preview?.part) return preview;
  const { id, was } = preview.part;
  return models?.some((model) => model.id === id && scaleOf(model) === was) ? preview : null;
}

export const askSize = (asked: AskedSize): void => set({ asked: [...state.asked, asked], fault: null });

/** The oldest size typed has been made or refused. */
export function settleSize(field: Field): void {
  set({ asked: state.asked.slice(1), settled: { ...state.settled, [field]: state.settled[field] + 1 } });
}

export const setScaleFault = (fault: { key: string; text: string } | null): void => {
  if (fault !== state.fault) set({ fault });
};

/** Forgets what was asked, for the tests. */
export const forgetSizes = (): void => set({ asked: [], settled: NONE, fault: null });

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
  setScaleFault(null);
});

whenProjectChanges(() => {
  forgetBase();
  set({ linked: true, preview: null, fault: null });
});
