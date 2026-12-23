// While shapes are picked for a face, the selection holds shapes of that face only: when the view goes to the other side (the switch,
// a step opened on another side, a click on a row that shows a face) the shapes of the face no longer up leave it.

import { useEffect } from "react";
import { shownBy } from "../model/pickingFace";
import { selectionOfFace } from "../model/selectionFace";
import { usePickView } from "./pickingNow";
import { useApp, useDispatch } from "./store";

export function useSelectionOfFace(): void {
  const { project, selection, arranging } = useApp();
  const dispatch = useDispatch();
  const face = shownBy(usePickView(false));
  const design = project.design;
  useEffect(() => {
    if (arranging) return;
    const kept = selectionOfFace(design, selection, face);
    if (kept !== selection) dispatch({ type: "setSelection", ids: [...kept] });
  }, [design, selection, face, arranging, dispatch]);
}
