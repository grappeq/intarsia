// The one part selected, why it cannot be turned where it cannot, and the point of it that a turn keeps in place: for the toolbar
// and for the Rotate mode, so that both say the same.

import type { Design, PlacedModel } from "../core/types";
import { inDrawing } from "../model/place";
import { partName } from "../model/scaledPart";
import { partGreyed, partsIn } from "../state/arrangeParts";
import { ANCHORS } from "../state/anchors";
import { useApp, useDispatch } from "../state/store";
import { turnPointForProject, useTurnPoint } from "../state/turnPoint";
import { useEffect } from "react";
import { usePartFile } from "./partFile";

export function usePartTurns(design: Design) {
  const { selection, selectedParts, project } = useApp();
  const dispatch = useDispatch();
  const file = usePartFile(design);
  const { anchor, zRef, setAnchor, setZRef } = useTurnPoint();
  /** The parts selected that are in the drawing. */
  const parts = partsIn(design, selectedParts).map((model) => model.id);
  /** The one part selected, when it is alone: no other part and no drawn shape with it. */
  const alone: PlacedModel | undefined = parts.length === 1 && selection.length === 0 ? partsIn(design, parts)[0] : undefined;
  const grey = partGreyed(selection.length, parts.length, { read: alone ? file.parts.has(partName(alone)) : false, writing: alone ? file.isWriting(alone) : false });
  // The point is the toolbar's to keep across tabs, but not from one project to the next.
  useEffect(() => turnPointForProject(project.id), [project.id]);
  const at = ANCHORS[anchor].at;

  // A change that changes nothing, such as a Z the part cannot go to, is no step to undo.
  const edit = (update: (d: Design) => Design, tag?: string) => dispatch({ type: "editDrawing", tag, at: Date.now(), update: (p) => inDrawing(p, update) });

  return { parts, alone, grey, at, anchor, zRef, setAnchor, setZRef, edit };
}
