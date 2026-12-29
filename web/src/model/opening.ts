// The loading of a project's parts when it is opened: one task from the first
// read until every part can be seen, which the header names and the 3D view
// shows as a card where the part will appear. Only a part that has not been
// read in the visit and not been shown in the project before starts it: an
// import has read its part already, and a turn, a move or another size of a
// part that is there is no loading. Free of the window, the reader and the
// core, which it is given, so that it can be tested.

import type { PlacedModel } from "../core/types";
import type { TaskHandle, Tasks } from "../state/tasks";
import type { ReadProgress } from "./reader";
import { partName } from "./scaledPart";

/** The task of the loading of parts: see `createOpening`. */
export const LOADING_KEY = "parts-loading";

export interface OpeningDeps {
  tasks: Pick<Tasks, "start">;
  /** Whether the part is read and held. */
  had(model: PlacedModel): boolean;
  /** Reads the part, telling how far it is where the reader can. */
  read(model: PlacedModel, onProgress: (progress: ReadProgress) => void): Promise<unknown>;
  /** Until the part can be seen: its outline, and in a 3D view its triangles. */
  see(model: PlacedModel): Promise<unknown> | null;
  /** Whether the part's shapes need not be checked after. */
  kept(model: PlacedModel): Promise<boolean>;
}

interface Item {
  model: PlacedModel;
  done: boolean;
  /** How far its reading is, 0 to 1, where the reader counts. */
  part: number | null;
  /** Whether its notes are kept; undefined until that is known. */
  kept?: boolean;
}

export function createOpening(deps: OpeningDeps) {
  /** The parts, by project and number, that are done with: shown, or not to be had. */
  const seen = new Set<string>();
  let project = "";
  let items = new Map<number, Item>();
  let task: TaskHandle | null = null;

  const key = (id: number) => `${project}:${id}`;

  function say(): void {
    const all = [...items.values()];
    if (all.every((item) => item.done)) {
      task?.end();
      task = null;
      items = new Map();
      return;
    }
    task ??= deps.tasks.start({ key: LOADING_KEY, label: "Loading", view: "design" });
    const first = all.find((item) => !item.done)!;
    if (all.length === 1) {
      // The second of two is the checking of its shapes, where they are not kept: it goes on in the part's row.
      task.update({ label: `Loading ${first.model.name}`, stage: "Reading the file", total: first.kept === false ? 2 : 1, done: 0, part: first.part });
      return;
    }
    // Which file the reader has in hand is not known here, so none is named; one that says how far it is, is the one.
    const read = all.find((item) => !item.done && item.part !== null && item.part < 1);
    task.update({ label: `Loading ${all.length} parts`, stage: "Reading the files", total: all.length, done: all.filter((item) => item.done).length, part: read?.part ?? null });
  }

  function load(model: PlacedModel): void {
    const item: Item = { model, done: false, part: null };
    items.set(model.id, item);
    const mine = project;
    /** Whether this is still the part that is waited for. */
    const now = () => project === mine && items.get(model.id) === item;
    void deps.kept(model).then(
      (kept) => {
        item.kept = kept;
        if (now()) say();
      },
      () => undefined,
    );
    void deps
      .read(model, ({ done, total }) => {
        // A file of one body is read in one go: the count says nothing of how far it is.
        item.part = total > 1 ? done / total : null;
        if (now()) say();
      })
      .then(() => deps.see(item.model))
      // Why it cannot be had is said beside the part.
      .catch(() => undefined)
      .then(() => {
        if (!now()) return;
        seen.add(key(model.id));
        item.done = true;
        say();
      });
  }

  /** The open project and its parts, each time either changes. */
  return function opened(projectId: string, models: readonly PlacedModel[]): void {
    if (projectId !== project) {
      // Another project's loading is a task of its own.
      task?.end();
      task = null;
      project = projectId;
      items = new Map();
    }
    const there = new Set(models.map((model) => model.id));
    for (const id of [...items.keys()]) if (!there.has(id)) items.delete(id);
    for (const model of models) {
      const item = items.get(model.id);
      if (item && partName(item.model) === partName(model)) {
        item.model = model;
        continue;
      }
      if (!item && seen.has(key(model.id))) continue;
      if (deps.had(model)) {
        seen.add(key(model.id));
        items.delete(model.id);
        continue;
      }
      load(model);
    }
    // Nothing to load and nothing going on: no task to start or end.
    if (items.size > 0 || task) say();
  };
}
