// What the "Make the first one" and "Add another" part of the panel says and allows, where the project has a part. Free of the window.

import type { Design, Project } from "../core/types";
import { boxOf, modelBox } from "../state/arrange";
import { isTied } from "./tie";
import type { Action } from "../state/store";

/** What an inlay button says while only a part's shapes are selected. */
export const INLAYS_FOR_DRAWN = "Inlays are for drawn shapes: draw over the part to inlay it.";

/** Whether the drawing has a part. */
export function hasPart(design: Pick<Design, "models">): boolean {
  return (design.models?.length ?? 0) > 0;
}

/** Whether the selection holds shapes, and every one of them is a part's: an inlay is for drawn shapes and refuses these. */
export function onlyPartShapes(design: Pick<Design, "regions">, selection: number[]): boolean {
  if (selection.length === 0) return false;
  const features = new Set(design.regions.filter((r) => r.feature !== undefined).map((r) => r.id));
  return selection.every((id) => features.has(id));
}

/** Whether the two inlay buttons are greyed: nothing selected, a shape that has an inlay, or only a part's shapes. */
export function inlaysGreyed(design: Pick<Design, "regions">, selection: number[], owned: number): boolean {
  return selection.length === 0 || owned > 0 || onlyPartShapes(design, selection);
}

/** The line above the choices: nothing to pick yet, what to click, or what is selected. */
export function newJobHint(design: Pick<Design, "regions" | "models">, selection: number[]): string {
  if (design.regions.length === 0) return "The stock has no shapes yet. Add a drawing or a part, draw shapes under Edit, or face the whole stock.";
  if (selection.length === 0) {
    return hasPart(design)
      ? "Click the part's shapes: areas for a Pocket, the outline for a Contour, round holes for Drilling."
      : "Click shapes in the drawing, then choose what to make from them. A shape that has an inlay opens it; Shift-click selects it instead, for an operation.";
  }
  return `${selection.length} shape${selection.length === 1 ? "" : "s"} selected. Choose what to make from ${selection.length === 1 ? "it" : "them"}:`;
}

/** What a click on a part's shape says while the drawing is edited: it cannot be moved, resized or deleted by hand. Null for a drawn shape or none. */
export const PART_SHAPE_CLICK = "This shape is the part's: move the part to move it.";
export function partShapeClick(design: Pick<Design, "regions">, id: number | null): string | null {
  if (id === null) return null;
  return design.regions.find((r) => r.id === id)?.feature !== undefined ? PART_SHAPE_CLICK : null;
}

/** Whether a step's own file is one the stock's list checks against a part, and its own card is not: it has depths from a part, or its shapes lie over a part's box. */
export function needsStockCheck(project: Pick<Project, "steps" | "design">, stepId: string): boolean {
  const step = project.steps.find((s) => s.id === stepId);
  const design = project.design;
  if (!step || !design || (design.models?.length ?? 0) === 0) return false;
  if (isTied(step)) return true;
  const own = design.regions.filter((r) => step.regionIds.includes(r.id));
  const box = boxOf(own);
  if (!box) return false;
  return (design.models ?? []).some((m) => {
    const [x0, y0, x1, y1] = modelBox(m);
    return box[0] < x1 && box[2] > x0 && box[1] < y1 && box[3] > y0;
  });
}

/**
 * Where "see Stock, step by step" of a step's own card goes: the step's place in the worked-out list, found by its id; and whether the
 * stock has to be worked out first, as it is not, or is of another project than the one now.
 */
export function stockAtStep(
  timeline: { project: Project; result: { steps: { stepId: string }[] } | null } | null,
  project: Pick<Project, "steps">,
  stepId: string,
): { work: boolean; at: number } {
  const own = project.steps.findIndex((s) => s.id === stepId) + 1;
  if (!timeline?.result || timeline.project !== project) return { work: true, at: own };
  const found = timeline.result.steps.findIndex((s) => s.stepId === stepId);
  return { work: false, at: found >= 0 ? found + 1 : timeline.result.steps.length };
}

/** What the link does once the stock is there to show: the point, then the stage. */
export function stockAtActions(at: number): Action[] {
  return [{ type: "setTimelineAt", at }, { type: "setStage", stage: "timeline" }];
}

/** The head of the note above the stock: where there is a part, the part's line says what the stock is, and this is short. */
export function stepNoteHead(at: number, total: number, name: string, hasParts: boolean): string {
  return `Step ${at} of ${total}: ${hasParts ? "after" : "the stock after"} "${name}".`;
}
