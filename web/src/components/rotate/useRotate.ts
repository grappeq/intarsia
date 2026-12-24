import { useEffect } from "react";
import { host } from "../../agent/host";
import type { Design } from "../../core/types";
import { turnPartIn } from "../../model/live";
import { inDrawing } from "../../model/place";
import { kindOf, NOTHING_TO_TURN, xyOff } from "../../model/rotateSums";
import { partsIn } from "../../state/arrangeParts";
import { keepAngles, rotateForProject, setRotating, useRotateState } from "../../state/rotateMode";
import { noteSelected, turnedNow } from "../../state/rotateTurned";
import { stillHeld, type TurnHost } from "../../state/rotateTurns";
import { useApp, useDispatch } from "../../state/store";
import { usePartTurns } from "../partTurns";

export function useRotate(design: Design) {
  const { selection, project } = useApp();
  const dispatch = useDispatch();
  const state = useRotateState();
  const { parts, alone, grey, anchor, zRef, setAnchor, setZRef } = usePartTurns(design);
  const shapes = selection.filter((id) => design.regions.some((region) => region.id === id));
  const kind = kindOf(shapes.length, parts.length);
  // A part alone waits for its file and its shapes, as it did: they are written anew for how it then stands.
  const off = kind === "none" ? NOTHING_TO_TURN : kind === "part" ? grey.turnXY : null;

  noteSelected(shapes.length + parts.length);
  const turned = turnedNow({ ...project, design }, { project: project.id, shapes, parts, anchor, zRef });
  if (turned?.part && !state.preview) keepAngles(turned.part.id, turned.exact);
  // What a held handle turns was changed, taken away or selected no longer: the drag is put back.
  useEffect(() => stillHeld(turned));

  /** The turns made in the app, or null before it is ready. */
  const turnHost = (): TurnHost | null => {
    const app = host();
    if (!app) return null;
    return {
      design: () => app.state().project.design,
      turned: (target) => turnedNow(app.state().project, target),
      turnPart: (id, angles, about, down) => turnPartIn(app, id, angles, about, down),
      edit: (update) => app.apply({ type: "editDrawing", update: (p) => inDrawing(p, update) }),
      say: (notice) => dispatch({ type: "notice", notice }),
      used: () => app.state().project.steps.flatMap((step) => step.regionIds),
      still: () => !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches,
      frame: (step) => void requestAnimationFrame(step),
      now: () => performance.now(),
    };
  };

  return { ...state, turned, kind, off, xyOff: off ?? xyOff(kind, parts.length), turnHost, parts, shapes, alone, models: partsIn(design, parts), anchor, zRef, setAnchor, setZRef };
}

export type Rotate = ReturnType<typeof useRotate>;

/** The mode ends when another project is opened, when the drawing is edited no longer, and when a drawing tool is chosen. */
export function useRotateEnds(): void {
  const { project, arranging, drawTool } = useApp();
  useEffect(() => rotateForProject(project.id), [project.id]);
  useEffect(() => {
    if (!arranging || drawTool) setRotating(false);
  }, [arranging, drawTool]);
}
