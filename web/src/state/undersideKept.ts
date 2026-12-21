// The one place a part's shapes of the other faces (the underside's and the edges') are held to the list and to the stock: when a
// change takes the last turn that brings a face up out of the list (deleted, switched off, or its steps moved), the shapes of that
// face no step holds go from the drawing in the same change, so that an undo brings them back and a project with no turn is what it
// was (`withUndersideTrimmed`); and when a change makes the stock larger or smaller, every such shape is moved by as much in the same
// change (`withStockCarried`), so that a height kept is never of another size than the stock's and no build reads a stale one. Not on
// loading or opening a project, which is as its file has it, nor on an undo or redo, which puts back what was.

import { facesBroughtUp } from "../model/facesUp";
import { withUndersideTrimmed } from "../model/undersides";
import { withStockCarried } from "../model/undersideThickness";
import { withUndersideUnlaid } from "../model/unlaid";
import type { AppState } from "./store";

/** The state after a change, with the shapes of the other faces carried to the new size and taken out where that change took away the turn that brought their face up. */
export function withUndersidesKept(before: Pick<AppState, "project">, next: AppState, action: { type: string }): AppState {
  if (next.project === before.project || ["loaded", "openProject", "undoDrawing", "redoDrawing"].includes(action.type)) return next;
  // Carried to the new size, then, for a part that now stands higher than the stock is thick and cannot be laid over, or does not stand
  // inside the material seen from an edge, its shapes of that face taken out or marked lost, so that no height below the bottom is kept
  // (`withUndersideUnlaid`).
  const carried = withUndersideUnlaid(withStockCarried(before.project, next.project));
  const state = carried === next.project ? next : { ...next, project: carried };
  const gone = facesBroughtUp(before.project.steps).some((face) => !facesBroughtUp(state.project.steps).includes(face));
  if (!gone) return state;
  const project = withUndersideTrimmed(state.project);
  return project === state.project ? state : { ...state, project };
}
