// Bringing a STEP file in as a task with its bar, for the page's own control
// and for an agent alike: its reading, then the finding of its shapes, with a
// Cancel. Free of the window: what it brings the part with is given.

import { bringModel, type BringAs, type Brought, type Bringing } from "../model/bring";
import { tasks, type Actor, type Tasks } from "./tasks";

/** The key of the task that reads drawings and parts. */
export const IMPORT = "import";

/** What the page says of a part whose bringing was called off. */
export const loadSaidCancelled = (name: string) => `Loading ${name} was cancelled. Nothing was added.`;

/** `bringModel`, shown as a task of two parts that can be called off: it then fails as `Cancelled`. `as`: see `BringAs`. */
export async function loadPart(file: { name: string; bytes: Uint8Array }, to: Bringing, by: Actor = "user", list: Tasks = tasks, as?: BringAs): Promise<Brought> {
  const stop = new AbortController();
  const task = list.start({ key: IMPORT, label: `Loading ${file.name}`, stage: "Reading the file", total: 2, place: "notice", view: "design", by, onCancel: () => stop.abort() });
  // The furthest the part in hand has been: a read begun anew, as when another is called off, does not take the bar back.
  let far = 0;
  const reach = (part: number) => {
    far = Math.max(far, part);
    task.update({ part: far });
  };
  try {
    return await bringModel(file, to, {
      signal: stop.signal,
      onRead: ({ done, total }) => {
        if (total > 0) reach(done / total);
      },
      onShapes: (part) => {
        if (part !== null) return reach(part);
        far = 0;
        task.update({ done: 1, stage: "Finding its shapes", part: null });
      },
      // The bar goes with its Cancel, which could do nothing more: the part is there to see while it is held against the stock.
      onPlacing: () => task.end(),
    }, as);
  } finally {
    task.end();
  }
}
