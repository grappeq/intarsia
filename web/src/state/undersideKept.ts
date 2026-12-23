// The one place a part's shapes of the other faces (the underside's and the edges') are held to the list and to the stock: when a
// change takes the last turn that brings a face up out of the list (deleted, switched off, or its steps moved), the shapes of that
// face no step holds go from the drawing in the same change, so that an undo brings them back and a project with no turn is what it
// was (`withUndersideTrimmed`); and when a change makes the stock larger or smaller, every such shape is moved by as much in the same
// change (`withStockCarried`), so that a height kept is never of another size than the stock's and no build reads a stale one. An undo or
// redo puts back the drawing as it was held for the stock of the snapshot it comes from, while the thickness stays as it is now: its
// shapes are carried from that stock to this one; none is taken out for a turn gone, so what was is put back. Not on loading or opening
// a project, which is as its file has it.

import { facesBroughtUp } from "../model/facesUp";
import { withUndersideTrimmed } from "../model/undersides";
import { withStockCarried } from "../model/undersideThickness";
import { withUndersideUnlaid } from "../model/unlaid";
import type { AppState } from "./store";

/** The state after a change, with the shapes of the other faces carried to the new size and taken out where that change took away the turn that brought their face up. */
export function withUndersidesKept(before: Pick<AppState, "project"> & Partial<Pick<AppState, "undo" | "redo">>, next: AppState, action: { type: string }): AppState {
  if (next.project === before.project || action.type === "loaded" || action.type === "openProject") return next;
  const undoing = action.type === "undoDrawing" || action.type === "redoDrawing";
  // The project whose stock the shapes of the drawing now in `next` were held for: for an undo or redo, the snapshot it comes from.
  const held = undoing ? (action.type === "undoDrawing" ? before.undo : before.redo)?.at(-1) : before.project;
  if (!held) return next;
  // Carried to the new size, then, for a part that now stands higher than the stock is thick and cannot be laid over, or does not stand
  // inside the material seen from an edge, its shapes of that face taken out or marked lost, so that no height below the bottom is kept
  // (`withUndersideUnlaid`).
  const carried = withUndersideUnlaid(withStockCarried(held, next.project));
  const state = carried === next.project ? next : { ...next, project: carried };
  if (undoing) return state;
  const gone = facesBroughtUp(before.project.steps).some((face) => !facesBroughtUp(state.project.steps).includes(face));
  if (!gone) return state;
  const project = withUndersideTrimmed(state.project);
  return project === state.project ? state : { ...state, project };
}
