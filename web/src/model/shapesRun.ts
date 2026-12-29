// The finding of a part's shapes as one piece of work: several questions to
// the core, the face first up, then each other face and angle the list wants,
// counted as one and called off together. Free of the window and the core,
// which it is given the calling off of, so that it can be tested.

import { Cancelled } from "../core/calls";
import type { CoreProgress } from "../core/protocol";

/** Who watches the shapes being found: told how far it is, 0 to 1, and able to call it off. */
export interface ShapesWatch {
  signal?: AbortSignal;
  onProgress?: (part: number) => void;
}

let runs = 0;

/**
 * One finding of `calls` questions, each with an equal share of the whole, so that what is told never goes back. `cancel` calls
 * off the core's work of a tag.
 */
export function createShapesRun(watch: ShapesWatch, calls: number, cancel: (tag: string) => unknown) {
  const tag = `shapes ${++runs}`;
  let next = 0;
  /** Whether the core says how far it is: until it does, nothing is told, and the work is shown as going on. */
  let counted = false;
  const off = () => void cancel(tag);
  watch.signal?.addEventListener("abort", off);
  /** Throws `Cancelled` once the work is called off. */
  const stopped = () => {
    if (watch.signal?.aborted) throw new Cancelled();
  };
  return {
    stopped,
    /** Asks the next question. `ask` is given the tag to ask it under and what to tell of its progress. */
    async call<T>(ask: (tag: string, onProgress: (progress: CoreProgress) => void) => Promise<T>): Promise<T> {
      stopped();
      const at = next++;
      const tell = (of: number) => watch.onProgress?.(Math.min(1, (at + of) / calls));
      try {
        return await ask(tag, (progress) => {
          if (progress.stage !== "shapes" || !(progress.total > 0)) return;
          counted = true;
          tell(Math.max(0, Math.min(1, progress.done / progress.total)));
        });
      } finally {
        if (counted) tell(1);
      }
    },
    /** The work is over: a calling off from now on calls off nothing. */
    end: () => watch.signal?.removeEventListener("abort", off),
  };
}

export type ShapesRun = ReturnType<typeof createShapesRun>;
