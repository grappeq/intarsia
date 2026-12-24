// What the Move mode shows of a drag before the change is made, which the toolbar, the drawing and the 3D view all read. Which mode
// is on is `editMode.ts`'s; the drag itself is `moveDrag.ts`'s. Kept outside any one component, as `turnPoint.ts` is.

import { useSyncExternalStore } from "react";
import type { HandleSide } from "../model/moveHandles";
import type { Box3, Caught } from "../model/moveSums";
import type { Axis, V3 } from "../model/turnRings";
import { whenModeChanges } from "./editMode";

/** A drag under way. */
export interface MovePreview {
  /** A handle's axis, or the selected thing itself. */
  kind: Axis | "body";
  /** Where the held handle lies. */
  side: HandleSide | null;
  shapes: readonly number[];
  parts: readonly number[];
  /** The selection's box as the drag began, and how far it has gone, held as the change will be. */
  was: Box3;
  by: V3;
  /** False while the pointer has not left where it was pressed: nothing is changed by letting go. */
  moved: boolean;
  caught: readonly Caught[];
}

export interface MoveState {
  preview: MovePreview | null;
  /** How the last preview ended: "back" puts what was moved where it was, "kept" leaves it, the change having been made. */
  ended: "back" | "kept";
}

let state: MoveState = { preview: null, ended: "kept" };
const listeners = new Set<() => void>();

export const moveState = (): MoveState => state;

export function subscribeMove(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

function set(next: MoveState): void {
  state = next;
  listeners.forEach((listener) => listener());
}

const previewNow = () => state.preview;
export const useMovePreview = (): MovePreview | null => useSyncExternalStore(subscribeMove, previewNow, previewNow);

export const showMove = (preview: MovePreview): void => set({ ...state, preview });

export function endMovePreview(ended: "back" | "kept"): void {
  if (state.preview) set({ preview: null, ended });
}

// The mode left, no drag is shown any more.
whenModeChanges((was) => {
  if (was === "move") endMovePreview("back");
});
