// The modes of the drawing's editing: Rotate, and Scale and Move when they are built. One is on at a time (`state/editMode.ts`),
// and the toolbar, the flat drawing, the 3D view, the key list and Escape go over this list without naming any of them.
//
// To add a mode:
// - its own files in `components/<name>/`, with its state in `state/<name>...` and its sums in `model/`; its entry is a `Mode`
//   (`mode.ts`) in `components/<name>/mode.tsx`;
// - a line in `MODES` below, in the order of the buttons (Move goes before Rotate, Scale after it, and their imports likewise);
//   its icon in `components/icons.tsx`, and a section in `docs/guide.md`;
// - from this folder it takes the round handle and the dot (`Handle2D.tsx` in the flat drawing, `scene.ts` in 3D), the room the
//   views have (`room.ts`) and the reference point grids (`ReferencePoints.tsx`). Its state registers with `whenModeChanges`
//   for what it forgets when it ends. A drag it gives to a pointer kit (`useHandleDrag`, `handlePointer`, or `drag` of
//   `ModeNow` for one of what is selected) is held by the kit (`drag.ts`): Escape, a change of mode and every other end that is
//   not a release call its `cancel`, which puts it back.
// A mode need not touch `ArrangeBar.tsx`, `DesignCanvas.tsx`, `Parts3D.tsx`, `ArrangePanel.tsx` or `editKeys.ts`, unless it takes
// over something that is there without any mode: the plain row's `PlaceFields.tsx` and `SizeFields.tsx`, the buttons of
// `AlignButtons.tsx`, the frame's `ResizeSquares.tsx`, the plain drag of `shapeDrag.ts`, or its rows in `editKeys.ts`.

import { useEffect } from "react";
import type { Design } from "../../core/types";
import { editMode, modeForProject, setEditMode, useEditMode } from "../../state/editMode";
import { useApp } from "../../state/store";
import { rotate } from "../rotate/mode";
import { scale } from "../scale/mode";
import type { Mode } from "./mode";

export const MODES: readonly Mode[] = [
  rotate,
  scale,
];

/** The mode that is on, or undefined. */
export const modeOn = (): Mode | undefined => MODES.find((mode) => mode.name === editMode());

/** Every mode as it is now, and the one that is on. */
export function useModes(design: Design) {
  const name = useEditMode();
  // A list that never changes: the hooks are called in the same order.
  const all = MODES.map((mode) => ({ mode, now: mode.use(design) }));
  return { all, on: all.find((one) => one.mode.name === name) };
}

/** A mode ends when another project is opened, when the drawing is edited no longer, and when a drawing tool is chosen. */
export function useModeEnds(): void {
  const { project, arranging, drawTool } = useApp();
  useEffect(() => modeForProject(project.id), [project.id]);
  useEffect(() => {
    if (!arranging || drawTool) setEditMode(null);
  }, [arranging, drawTool]);
}

/**
 * Escape while the drawing is edited. The order: a drag that is held is put back, which the drag's own listener does before this
 * hears of the key; then a drawing tool is put away; then the mode's own step is taken back; then the mode ends; and without any
 * of those the selection is cleared.
 */
export function pressEscape(page: { drawTool: boolean; putToolAway(): void; clearSelection(): void }): void {
  const mode = modeOn();
  if (page.drawTool) page.putToolAway();
  else if (mode?.escape?.()) return;
  else if (mode) setEditMode(null);
  else page.clearSelection();
}
