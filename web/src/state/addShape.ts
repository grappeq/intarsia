// Add on the page: one shape at a time, brought in as a task, and then the mode ends and the new part is selected, unless the
// user has gone on to something else meanwhile. Free of the window: what it works with is given to it.

import { isCancelled } from "../core/calls";
import type { Project } from "../core/types";
import { madeName } from "../model/addMade";
import type { Brought } from "../model/bring";
import { madeFault, type MadeShape } from "../model/madeShape";
import { editMode, endMode, subscribeEditMode } from "./editMode";
import { loadSaidCancelled } from "./loadPart";
import { madeState, setAdding } from "./madeMode";

export interface AddHost {
  /** The open project, and the drawing's selection in one line, as they are now. */
  now(): { project: Project; selected: string };
  /** `loadMade`. */
  load(shape: MadeShape): Promise<Brought>;
  select(part: number): void;
  say(notice: { kind: "info" | "error"; text: string }): void;
}

export async function addShape(shape: MadeShape, host: AddHost): Promise<void> {
  if (madeState().adding || madeFault(shape)) return;
  const before = host.now();
  const mode = editMode();
  const name = madeName(shape.kind, before.project.design?.models ?? []);
  setAdding(true);
  // The mode left and come back to is the user's own doing too.
  let left = false;
  const unhear = subscribeEditMode(() => {
    if (editMode() !== mode) left = true;
  });
  try {
    const brought = await host.load(shape);
    const after = host.now();
    if (brought.how === "placed" && !left && after.project.id === before.project.id && after.selected === before.selected) {
      if (mode === shape.kind) endMode(mode);
      host.select(brought.placed.id);
    }
    host.say({ kind: "info", text: brought.text });
  } catch (error) {
    // Called off is no error.
    if (isCancelled(error)) host.say({ kind: "info", text: loadSaidCancelled(name) });
    else host.say({ kind: "error", text: error instanceof Error ? error.message : String(error) });
  } finally {
    unhear();
    setAdding(false);
  }
}
