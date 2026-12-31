// Whether the drawing is looked at in 3D, with the parts in the stock, in
// place of the drawing from above. With a part it always opens in 3D, while
// shapes are picked and while the drawing is edited; the drawing, once asked
// for, stays until another project is opened or the page is loaded again.
// Free of the window, so that it can be tested.

import { useSyncExternalStore } from "react";
import type { Design, Step, Task } from "../core/types";
import { canTie, shapeKinds } from "../model/tie";
import { turnedModel } from "../model/turningNew";

/** What was chosen of 3D (true) or the drawing (false): while shapes are picked, and while the drawing is edited. Left out, nothing was. */
export interface ViewChoice {
  pick?: boolean;
  edit?: boolean;
}

const NOTHING_CHOSEN: ViewChoice = {};
let chosen: { project: string; choice: ViewChoice } | null = null;
const listeners = new Set<() => void>();

/** The choice made in the project open: held by the page alone, so that a project always opens as `solidShown` has it with none. */
export const viewChoice = {
  of: (project: string): ViewChoice => (chosen?.project === project ? chosen.choice : NOTHING_CHOSEN),
  set: (project: string, change: ViewChoice) => {
    chosen = { project, choice: { ...viewChoice.of(project), ...change } };
    listeners.forEach((listener) => listener());
  },
  /** Another project was opened: what was chosen in the one before is dropped. */
  opened: (project: string) => {
    if (chosen && chosen.project !== project) chosen = null;
  },
  subscribe: (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
};

export function useViewChoice(project: string): ViewChoice {
  const now = () => viewChoice.of(project);
  return useSyncExternalStore(viewChoice.subscribe, now, now);
}

/**
 * Whether a step open is one whose shapes the 3D view does not show: one with drawn shapes, or of a kind that takes no part's
 * shapes, as an inlay or a facing, where there are drawn ones to pick. The drawing is shown for it, without the choice made being
 * touched. A step that turns a part as it cuts, as a lathe profile, is of the part and never such a one.
 */
export function drawnStepOpen(step: Pick<Step, "task" | "regionIds"> | undefined, design: Design): boolean {
  if (!step || turnedModel(step.task) !== null) return false;
  const kind = shapeKinds(design);
  if (!canTie(step.task)) return design.regions.some((region) => kind(region) === "drawn");
  return design.regions.some((region) => step.regionIds.includes(region.id) && kind(region) === "drawn");
}

/** Whether what a step cuts is clicked on the part in 3D: the faces of a lathe profile on picked faces, grooves, and a thread on the bar's peg or drawn thread. */
export const pickedOnPart = (task: Task | undefined): boolean => task?.type === "grooves" || task?.type === "bar_thread" || (task?.type === "lathe" && task.faces !== undefined);

/**
 * Whether what is done while editing needs the drawing, which then stays until Edit is left or 3D asked for: a drawing tool is taken up, or drawn shapes alone are
 * selected, as those of a drawing just brought in. 3D shows neither. Only with a part: without one the drawing is shown anyway,
 * and a part brought in later is to open in 3D.
 */
export function editNeedsDrawing(now: { arranging: boolean; drawTool: boolean; selection: readonly number[]; parts: number }, design: Design): boolean {
  if (!now.arranging || (design.models ?? []).length === 0) return false;
  if (now.drawTool) return true;
  if (now.selection.length === 0 || now.parts > 0) return false;
  const kind = shapeKinds(design);
  return design.regions.some((region) => now.selection.includes(region.id) && kind(region) === "drawn");
}

/** Whether 3D is there to be asked for: with a part, and while a bar on the 4th axis is edited, which shows how it is held. */
export const solidOffered = (now: { arranging: boolean; hasModels: boolean; isBar?: boolean }): boolean => now.hasModels || (now.arranging && !!now.isBar);

/**
 * Whether the 3D view is shown while a turn step is open: where there is a part, unless the drawing was asked for while the turn is
 * open (`chosen`). With it off, the drawing or the edge's page is the switch's side, as without a turn.
 */
export const turnSolidShown = (hasModels: boolean, chosen?: boolean): boolean => hasModels && (chosen ?? true);

let turnChosen: { id: string; on: boolean } | null = null;
const turnListeners = new Set<() => void>();

/** Whether 3D was switched off or on for the open turn: the view's switch sets it, and the turn's panel reads it to offer 3D again. */
export const turnSolidChoice = {
  of: (): { id: string; on: boolean } | null => turnChosen,
  set: (id: string, on: boolean) => {
    turnChosen = { id, on };
    turnListeners.forEach((listener) => listener());
  },
  subscribe: (listener: () => void) => {
    turnListeners.add(listener);
    return () => void turnListeners.delete(listener);
  },
};

/** `turnSolidShown` for the turn `stepId`, with what was chosen for it. */
export function useTurnSolidShown(stepId: string | null, hasModels: boolean): boolean {
  const chosen = useSyncExternalStore(turnSolidChoice.subscribe, turnSolidChoice.of, turnSolidChoice.of);
  return turnSolidShown(hasModels, chosen && chosen.id === stepId ? chosen.on : undefined);
}

/**
 * Whether the 3D view is shown: only where offered (`solidOffered`), and there unless the drawing was chosen (`choice`). A bar with no part
 * is edited on the drawing until 3D is asked for. While picking with a step of drawn shapes open, the drawing, unless 3D was asked for while it is open (`stepSolid`).
 */
export function solidShown(now: { arranging: boolean; hasModels: boolean; isBar?: boolean; choice: ViewChoice; drawnStep?: boolean; stepSolid?: boolean; placing?: boolean }): boolean {
  // Tabs are placed, and edges kept free of them, by clicks on the drawing alone.
  if (!solidOffered(now) || now.placing) return false;
  if (now.arranging) return now.choice.edit ?? now.hasModels;
  return now.drawnStep ? (now.stepSolid ?? false) : (now.choice.pick ?? true);
}
