// Turning the one part selected a quarter about X, Y or Z, for the toolbar and for the rings in 3D: the same code, so that both
// turn a part the same way and are greyed for the same reasons.

import type { Design, PlacedModel } from "../core/types";
import { inDrawing } from "../model/place";
import { partGreyed, partsIn, partTurnedInPlace, turnSelection } from "../state/arrangeParts";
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
  const grey = partGreyed(selection.length, parts.length, { read: alone ? file.parts.has(alone.fingerprint) : false, writing: alone ? file.isWriting(alone) : false });
  // The point is the toolbar's to keep across tabs, but not from one project to the next.
  useEffect(() => turnPointForProject(project.id), [project.id]);
  const at = ANCHORS[anchor].at;

  // A change that changes nothing, such as a Z the part cannot go to, is no step to undo.
  const edit = (update: (d: Design) => Design, tag?: string) => dispatch({ type: "editDrawing", tag, at: Date.now(), update: (p) => inDrawing(p, update) });

  /** Turns the one part selected a quarter about X or Y, through the core: its shapes are written anew for the side then up. */
  const turnAbout = (axis: "x" | "y", sign: 1 | -1) => {
    if (!alone || grey.turnXY) return;
    file.rewrite(alone, "side", (m) => partTurnedInPlace(m, axis, sign, at, zRef));
  };
  /** Turns the selection about Z, a part with what is drawn over it as one, the reference point of its box staying put. */
  const turnZ = (degrees: number) => edit((d) => turnSelection(d, selection, parts, degrees, at));

  return { parts, alone, grey, at, isWriting: file.isWriting, anchor, zRef, setAnchor, setZRef, edit, turnAbout, turnZ };
}
