// The one place a part's underside shapes are held to the list's turns: when a change takes the last turn that counts out of the
// list (deleted, switched off, or its steps moved), those no step holds go from the drawing in the same change, so that an undo
// brings them back and a project with no turn is what it was. Those a step holds stay (`withUndersideTrimmed`). Not on loading or
// opening a project, which is as its file has it, nor on an undo or redo, which puts back what was.

import { turnCounts, withUndersideTrimmed } from "../model/undersides";
import type { AppState } from "./store";

/** The state after a change, with the underside shapes taken out where that change took the list's last turn away. */
export function withUndersidesKept(before: Pick<AppState, "project">, next: AppState, action: { type: string }): AppState {
  if (next.project === before.project || ["loaded", "openProject", "undoDrawing", "redoDrawing"].includes(action.type)) return next;
  if (!turnCounts(before.project.steps) || turnCounts(next.project.steps)) return next;
  const project = withUndersideTrimmed(next.project);
  return project === next.project ? next : { ...next, project };
}
