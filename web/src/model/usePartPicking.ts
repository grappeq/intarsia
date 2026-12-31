// What is picked on the parts in the 3D view now (`PartPicking`): the faces of the open lathe profile, the grooves of the open
// grooves step, the pegs and drawn threads of the open thread on the bar, or with no step open and the bar on the 4th axis the
// grooves of any part, or nothing.

import { useEffect, useRef } from "react";
import type { PlacedModel, Project, Step } from "../core/types";
import { barPointed, useBarPointed } from "../state/barPointed";
import { grooveChoice, pickFree, useGrooveChoice, useGroovePointed } from "../state/grooveChoice";
import { useApp, useDispatch } from "../state/store";
import { choiceFor } from "./grooves";
import { toggledFace } from "./latheFaces";
import { barThreadPicking, READING } from "./barPicking";
import { facesPicking, groovePicking, type PartPicking } from "./partPicking";
import { threadTriangles, type PartMesh } from "./threadSurface";
import { usePegs } from "./useBarThread";
import { useBarFaces } from "./useBarFaces";
import { useGrooveLists } from "./useGrooveLists";

const NONE: PlacedModel[] = [];

/** `meshes` are the parts' triangles by their id, as the bar first lies, and `axis` where its axis lies across it (Y, Z). */
export function usePartPicking(project: Project, active: Step | undefined, models: PlacedModel[], arranging: boolean, meshes: readonly (PartMesh & { id: number })[], axis: [number, number]): PartPicking | null {
  const dispatch = useDispatch();
  const { selection, selectedParts } = useApp();
  const stored = useGrooveChoice();
  const pointed = useGroovePointed();
  const onFaces = !arranging && active?.task.type === "lathe" && active.task.faces ? { id: active.id, task: active.task, faces: active.task.faces } : null;
  const onGrooves = !arranging && active?.task.type === "grooves" ? { id: active.id, task: active.task } : null;
  const free = !arranging && !active && project.base.held === "axis";
  const barFaces = useBarFaces(project, onFaces ? models.find((one) => one.id === onFaces.task.model) : undefined);
  const onThread = !arranging && active?.task.type === "bar_thread" ? { id: active.id, task: active.task } : null;
  const threadModel = onThread ? models.find((one) => one.id === onThread.task.model) : undefined;
  const wanted = onGrooves ? models.filter((one) => one.id === onGrooves.task.model) : threadModel ? [threadModel] : free ? models : NONE;
  const lists = useGrooveLists(project, wanted);
  const pegs = usePegs(project, threadModel);
  const rowPointed = useBarPointed();
  // Which triangles are of a drawn thread, worked out once for a part's mesh and list.
  const surfaces = useRef(new WeakMap<object, { mesh: Float32Array; axis: string; of: Uint16Array }>());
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
  if (!onGrooves && !onThread && !free) return null;
  const list = (part: number) => {
    const model = wanted.find((one) => one.id === part);
    const answer = model && lists.of(model);
    return answer && "list" in answer ? answer.list : null;
  };
  const surface = (part: number) => {
    const found = list(part);
    const mesh = meshes.find((one) => one.id === part);
    if (!found || !mesh || found.threads.length === 0) return null;
    const had = surfaces.current.get(found);
    if (had && had.mesh === mesh.triangles && had.axis === `${axis}`) return had.of;
    const of = threadTriangles(mesh, found.of, found.threads, axis);
    surfaces.current.set(found, { mesh: mesh.triangles, axis: `${axis}`, of });
    return of;
  };
  if (onThread) {
    const said = threadModel && lists.of(threadModel);
    const found = threadModel ? list(threadModel.id) : null;
    const known = !!said && !!pegs;
    const pegList = pegs && "list" in pegs ? pegs.list : null;
    const refused = said && "refused" in said && pegs && "refused" in pegs ? pegs.refused : null;
    return barThreadPicking({
      model: onThread.task.model,
      key: `${lists.looks}:${known}:${JSON.stringify([onThread.task.drawn, onThread.task.from, onThread.task.to, onThread.task.diameter, onThread.task.pitch])}`,
      lists: known && !refused ? { grooves: found, pegs: pegList } : null,
      refused,
      task: onThread.task,
      threads: surface(onThread.task.model),
      pointed: rowPointed?.from === "row" ? rowPointed.key : null,
      choose: (change) => dispatch({ type: "updateStep", id: onThread.id, update: (j) => (j.task.type === "bar_thread" ? { ...j, task: { ...j.task, ...change } } : j) }),
      onPointed: (key) => barPointed.set(key === null ? null : { key, from: "view" }),
    });
  }
  const picked = (part: number) => (onGrooves ? onGrooves.task.picked : choice?.model === part ? choice.picked : []);
  const hotThread = onGrooves && rowPointed?.from === "row" ? Number(/^drawn-(\d+)$/.exec(rowPointed.key)?.[1] ?? -1) : -1;
  return groovePicking({
    free,
    key: `${lists.looks}:${hotThread}:${wanted.map((one) => `${one.id}=${JSON.stringify(picked(one.id))}`).join(";")}`,
    surface: free ? surface : undefined,
    alsoHot: (part) => list(part)?.threads[hotThread]?.grooves ?? [],
    onHot: onGrooves
      ? (hot) => {
          const thread = hot ? (list(hot.part)?.threads.findIndex((one) => one.grooves.includes(hot.groove)) ?? -1) : -1;
          barPointed.set(thread < 0 ? null : { key: `drawn-${thread}`, from: "view" });
        }
      : undefined,
    unread: (part) => (onGrooves && wanted.some((one) => one.id === part) && !lists.of(wanted[0]) ? READING.replace("pegs and threads", "grooves") : null),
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
