// The search for a part's notes where nothing of them is kept: the core finds
// the part's shapes, which takes long for a dense part, in a worker of its own,
// so that nothing else waits for it. The worker is started when there is a
// search and ended when none is left, so that its memory is given back. One
// search at a time, watched as a task while it has its turn. Free of the window
// and the core, which it is given, so that it can be tested.

import { Cancelled } from "../core/calls";
import type { CoreProgress } from "../core/protocol";
import type { PlacedModel } from "../core/types";
import type { Tasks } from "../state/tasks";
import { standingKey, type Found } from "./notes";

/** The task of the search for a part's notes: see `createNotesSearch`. */
export const checkKey = (model: PlacedModel): string => `shapes-check:${standingKey(model)}`;

/** A worker's core: as much of it as is needed to end it. Ended, its calls fail. */
export interface Ending {
  dispose(): void;
}

/**
 * One job at a time in a core of its own, made by `spawn` for the first job and ended when no job is left, or after one that
 * failed. A job that is called off ends the core at once, which cannot be told to leave off otherwise.
 */
export function createLoneCore<C extends Ending>(spawn: () => C) {
  let core: C | null = null;
  let waiting = 0;
  let turn: Promise<unknown> = Promise.resolve();

  const end = () => {
    core?.dispose();
    core = null;
  };

  return function run<T>(signal: AbortSignal, job: (core: C) => Promise<T>): Promise<T> {
    if (signal.aborted) return Promise.reject(new Cancelled());
    waiting++;
    let off = () => {};
    const calledOff = new Promise<never>((_, reject) => {
      off = () => reject(new Cancelled());
      signal.addEventListener("abort", off);
    });
    const done = turn.then(async () => {
      if (signal.aborted) throw new Cancelled();
      let failed = true;
      const mine = () => end();
      signal.addEventListener("abort", mine);
      try {
        core ??= spawn();
        // Also where the job itself does not hear that its core is gone.
        const made = await Promise.race([job(core), calledOff]);
        failed = false;
        return made;
      } finally {
        signal.removeEventListener("abort", mine);
        if (failed) end();
      }
    });
    const over = () => {
      signal.removeEventListener("abort", off);
      if (--waiting === 0) end();
    };
    turn = done.then(over, over);
    // One called off while it waits for its turn is answered at once.
    return Promise.race([done, calledOff]);
  };
}

/**
 * The search for a part's notes, in a core of its own. `part` reads the part; `ask` asks that core for what it finds of it, and
 * tells how far it is. While it has its turn it is a task, "Checking shapes", which the header names when nothing else goes on.
 */
export function createNotesSearch<C extends Ending, P>(deps: {
  spawn: () => C;
  part: (model: PlacedModel) => Promise<P>;
  ask: (core: C, part: P, model: PlacedModel, onProgress: (progress: CoreProgress) => void) => Promise<Found>;
  tasks: Pick<Tasks, "start">;
}) {
  const run = createLoneCore(deps.spawn);
  return async (model: PlacedModel, signal: AbortSignal): Promise<Found> => {
    const part = await deps.part(model);
    return run(signal, async (core) => {
      const task = deps.tasks.start({ key: checkKey(model), label: "Checking shapes", view: "design", cover: true, percent: true });
      // Ended as soon as it is called off, not when the core has let go.
      const end = () => task.end();
      signal.addEventListener("abort", end);
      try {
        return await deps.ask(core, part, model, (progress) => {
          if (progress.stage === "shapes" && progress.total > 0) task.update({ part: progress.done / progress.total });
        });
      } finally {
        signal.removeEventListener("abort", end);
        task.end();
      }
    });
  };
}
