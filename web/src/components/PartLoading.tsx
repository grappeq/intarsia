// What is shown of a part that takes long: the loading of a project's parts
// when it is opened (a task the header names and the 3D view shows as a card,
// model/opening.ts), and in a part's row the bar of the checking of its shapes
// (model/shapesSearch.ts).

import { useEffect, useSyncExternalStore } from "react";
import type { PlacedModel } from "../core/types";
import { featureNotes, meshes, outlines, partOf } from "../model/live";
import { createOpening, LOADING_KEY } from "../model/opening";
import { checkKey } from "../model/shapesSearch";
import { useApp } from "../state/store";
import { tasks } from "../state/tasks";
import { Bar } from "./Progress";
import "./partLoading.css";

/** The task of a kind, or null. Unlike `useTask`, it draws again only when that task changes, not with every other. */
function useOneTask(key: string) {
  const now = () => tasks.find(key);
  return useSyncExternalStore(tasks.subscribe, now, now);
}

/** The task of the loading of the project's parts, or null. */
export const useLoading = () => useOneTask(LOADING_KEY);

/** How many 3D views of the drawing are on screen: with one, a part is seen only once its triangles are worked out. */
let in3d = 0;

/** For the 3D view of the drawing: says it is on screen. */
export function useShows3d(): void {
  useEffect(() => {
    in3d++;
    return () => void in3d--;
  }, []);
}

const opened = createOpening({
  tasks,
  had: (model) => partOf.had(model),
  read: (model, onProgress) => partOf(model, undefined, { onProgress }),
  see: (model) => Promise.all([outlines.ask(model), in3d > 0 ? meshes.ask(model) : null]),
  kept: (model) => featureNotes.kept(model),
});

/** Follows the parts of the open project: what is loaded of them is shown, and what was asked of a part that is gone is called off. */
export function useOpeningParts(): void {
  const { project } = useApp();
  const models = project.design?.models;
  useEffect(() => {
    opened(project.id, models ?? []);
    featureNotes.only(models ?? []);
  }, [project.id, models]);
}

/** Under a part's row in the layers, while its shapes are checked: a thin bar. */
export function PartChecking({ model }: { model: PlacedModel }) {
  const task = useOneTask(checkKey(model));
  if (!task?.shown) return null;
  return (
    <div className="part-checking" role="status">
      <Bar task={task} />
      <span className="muted">Checking its shapes</span>
    </div>
  );
}
