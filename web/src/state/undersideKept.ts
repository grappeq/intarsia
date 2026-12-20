// The one place a part's underside shapes are held to the list and to the stock: when a change takes the last turn that counts out of
// the list (deleted, switched off, or its steps moved), those no step holds go from the drawing in the same change, so that an undo
// brings them back and a project with no turn is what it was (`withUndersideTrimmed`); and when a change makes the stock thicker or
// thinner, every underside shape is raised or lowered by as much in the same change (`withThicknessCarried`), so that a height kept
// is never of another thickness than the stock's and no build reads a stale one. Not on loading or opening a project, which is as its
// file has it, nor on an undo or redo, which puts back what was.

import { turnCounts, withUndersideTrimmed } from "../model/undersides";
import { withThicknessCarried } from "../model/undersideThickness";
import { withUndersideUnlaid } from "../model/unlaid";
import type { AppState } from "./store";

/** The state after a change, with the underside shapes carried to the new thickness and taken out where that change took the list's last turn away. */
export function withUndersidesKept(before: Pick<AppState, "project">, next: AppState, action: { type: string }): AppState {
  if (next.project === before.project || ["loaded", "openProject", "undoDrawing", "redoDrawing"].includes(action.type)) return next;
  // Carried to the new thickness, then, for a part that now stands higher than the stock is thick and cannot be laid over, its underside
  // shapes taken out or marked lost, so that no height below the bottom is kept (`withUndersideUnlaid`).
  const carried = withUndersideUnlaid(withThicknessCarried(before.project, next.project));
  const state = carried === next.project ? next : { ...next, project: carried };
  if (!turnCounts(before.project.steps) || turnCounts(state.project.steps)) return state;
  const project = withUndersideTrimmed(state.project);
  return project === state.project ? state : { ...state, project };
}
