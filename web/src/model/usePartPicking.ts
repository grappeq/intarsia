// What is picked on the parts in the 3D view now (`PartPicking`): the faces of the open lathe profile, the grooves of the open
// grooves step, or with no step open and the bar on the 4th axis the grooves of any part, or nothing.

import { useEffect } from "react";
import type { PlacedModel, Project, Step } from "../core/types";
import { grooveChoice, pickFree, useGrooveChoice, useGroovePointed } from "../state/grooveChoice";
import { useApp, useDispatch } from "../state/store";
import { choiceFor } from "./grooves";
import { toggledFace } from "./latheFaces";
import { facesPicking, groovePicking, type PartPicking } from "./partPicking";
import { useBarFaces } from "./useBarFaces";
import { useGrooveLists } from "./useGrooveLists";

const NONE: PlacedModel[] = [];

export function usePartPicking(project: Project, active: Step | undefined, models: PlacedModel[], arranging: boolean): PartPicking | null {
  const dispatch = useDispatch();
  const { selection, selectedParts } = useApp();
  const stored = useGrooveChoice();
  const pointed = useGroovePointed();
  const onFaces = !arranging && active?.task.type === "lathe" && active.task.faces ? { id: active.id, task: active.task, faces: active.task.faces } : null;
  const onGrooves = !arranging && active?.task.type === "grooves" ? { id: active.id, task: active.task } : null;
  const free = !arranging && !active && project.base.held === "axis";
  const barFaces = useBarFaces(project, onFaces ? models.find((one) => one.id === onFaces.task.model) : undefined);
  const wanted = onGrooves ? models.filter((one) => one.id === onGrooves.task.model) : free ? models : NONE;
  const lists = useGrooveLists(project, wanted);
  const choice = free ? choiceFor(stored, project) : null;

  // Escape takes out what was picked with no step open.
  const chosen = choice !== null;
  useEffect(() => {
    if (!chosen) return;
    const away = (e: KeyboardEvent) => e.key === "Escape" && grooveChoice.clear();
    window.addEventListener("keydown", away);
    return () => window.removeEventListener("keydown", away);
  }, [chosen]);

  if (onFaces) {
    const faces = barFaces.faces;
    return facesPicking({ model: onFaces.task.model, faces, why: barFaces.why, picked: onFaces.faces.picked }, (face) => {
      const pick = faces?.[face]?.pick;
      if (!faces || !pick) return;
      dispatch({ type: "updateStep", id: onFaces.id, update: (j) => (j.task.type === "lathe" && j.task.faces ? { ...j, task: { ...j.task, faces: { ...j.task.faces, picked: toggledFace(faces, j.task.faces.picked, pick) } } } : j) });
    });
  }
  if (!onGrooves && !free) return null;
  const list = (part: number) => {
    const model = wanted.find((one) => one.id === part);
    const answer = model && lists.of(model);
    return answer && "list" in answer ? answer.list : null;
  };
  const picked = (part: number) => (onGrooves ? onGrooves.task.picked : choice?.model === part ? choice.picked : []);
  return groovePicking({
    free,
    key: `${lists.looks}:${wanted.map((one) => `${one.id}=${JSON.stringify(picked(one.id))}`).join(";")}`,
    list,
    picked,
    lit: pointed === "row",
    set: (part, next) => {
      if (onGrooves) dispatch({ type: "updateStep", id: onGrooves.id, update: (j) => (j.task.type === "grooves" ? { ...j, task: { ...j.task, picked: next } } : j) });
      else pickFree({ project: project.id, model: part, picked: next }, selection.length + selectedParts.length, () => dispatch({ type: "setSelection", ids: [] }));
    },
    onPicked: (on) => grooveChoice.point(on && onGrooves ? "groove" : null),
  });
}
