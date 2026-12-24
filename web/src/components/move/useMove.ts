// The Move mode as the page has it now: what of the selection it moves, and the drags it begins.

import { useEffect, useRef } from "react";
import type { Design } from "../../core/types";
import { hasPart } from "../../model/choices";
import { inDrawing } from "../../model/place";
import { selectionBox3 } from "../../model/moveSums";
import { ANCHORS } from "../../state/anchors";
import { useEditMode } from "../../state/editMode";
import { dragMove, heldOf, movable, moveDragging, onFirstMove, stillHeld, type MoveStart } from "../../state/moveDrag";
import { useMovePreview } from "../../state/moveMode";
import { useApp, useDispatch } from "../../state/store";
import { useTurnPoint } from "../../state/turnPoint";

export function useMove(design: Design) {
  const { selection, selectedParts, project } = useApp();
  const dispatch = useDispatch();
  const { anchor, zRef } = useTurnPoint();
  const preview = useMovePreview();
  const on = useEditMode() === "move";
  const { shapes, parts } = movable(design, selection, selectedParts);
  const thickness = project.base.thickness;
  const why = shapes.length + parts.length > 0 ? null : hasPart(design) ? "Select a shape or a part to move" : "Select a shape to move";

  // What a held drag holds was changed, taken away or selected no longer: the drag is put back.
  useEffect(() => stillHeld(moveDragging() ? heldOf(project.id, design, shapes, parts, thickness) : null));

  const latest = useRef({ project: project.id, design, shapes, parts, thickness, anchor: ANCHORS[anchor].at, zRef });
  latest.current = { project: project.id, design, shapes, parts, thickness, anchor: ANCHORS[anchor].at, zRef };
  /** Begins a drag of what is selected, or of the handle `how` says. */
  const drag = (from: Pick<MoveStart, "sight" | "pointer" | "unit" | "how" | "ended">) =>
    onFirstMove(() => dragMove({ ...latest.current, edit: (update) => dispatch({ type: "editDrawing", update: (p) => inDrawing(p, update) }), ...from }), from.ended);

  const box = on ? selectionBox3(design, shapes, parts, thickness) : null;
  return { design, on, why, preview, shapes, parts, anchor, zRef, thickness, box, drag };
}

export type Move = ReturnType<typeof useMove>;
