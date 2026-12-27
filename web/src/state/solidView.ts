// Whether the drawing is looked at in 3D, with the parts in the stock, in
// place of the drawing from above. While shapes are picked it is, when the
// drawing has a part, unless the 2D drawing was chosen in this browser; while
// the drawing is edited it is only when asked for, each time. Free of the
// window, so that it can be tested: the page keeps the choice.

import type { Design, Step } from "../core/types";
import { canTie, shapeKinds } from "../model/tie";

/** Where the browser keeps the choice of 2D or 3D while shapes are picked. */
export const PICK_VIEW_KEY = "inlay.pickView";

/** Whether shapes are picked in 3D, by the choice kept: "2d" for the drawing; anything else, or none, for 3D. */
export const pickIn3d = (kept: string | null): boolean => kept !== "2d";

/** What is kept of a choice of 3D, or of the drawing, while shapes are picked. */
export const keptPickView = (solid: boolean): string => (solid ? "3d" : "2d");

/**
 * Whether a step open is one whose shapes the 3D view does not show: of a kind that takes no part's shapes, as an inlay or a facing,
 * or one with drawn shapes. The drawing is shown for it, without the choice kept being touched.
 */
export function drawnStepOpen(step: Pick<Step, "task" | "regionIds"> | undefined, design: Design): boolean {
  if (!step) return false;
  if (!canTie(step.task)) return true;
  const kind = shapeKinds(design);
  return design.regions.some((region) => step.regionIds.includes(region.id) && kind(region) === "drawn");
}

/** Whether 3D is there to be asked for: with a part, and while a bar on the 4th axis is edited, which shows how it is held. */
export const solidOffered = (now: { arranging: boolean; hasModels: boolean; isBar?: boolean }): boolean => now.hasModels || (now.arranging && !!now.isBar);

/**
 * Whether the 3D view is shown while a turn step is open: where there is a part, unless the drawing was asked for while the turn is
 * open (`chosen`). With it off, the drawing or the edge's page is the switch's side, as without a turn.
 */
export const turnSolidShown = (hasModels: boolean, chosen?: boolean): boolean => hasModels && (chosen ?? true);

/**
 * Whether the 3D view is shown: only where offered (`solidOffered`); while editing as asked there; while picking as chosen in this browser, but
 * with a step of drawn shapes open, the drawing, unless 3D was asked for while it is open (`stepSolid`).
 */
export function solidShown(now: { arranging: boolean; hasModels: boolean; isBar?: boolean; editSolid: boolean; pickSolid: boolean; drawnStep?: boolean; stepSolid?: boolean }): boolean {
  if (!solidOffered(now)) return false;
  if (now.arranging) return now.editSolid;
  return now.drawnStep ? (now.stepSolid ?? false) : now.pickSolid;
}
