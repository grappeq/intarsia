// What the "Make the first one" and "Add another" part of the panel says and allows, where the project has a part. Free of the window.

import type { Design, Project } from "../core/types";
import { boxOf, modelBox } from "../state/arrange";
import { facingMargin } from "../state/reachBands";
import { boxOnStock } from "./facingDepth";
import { isTied } from "./tie";
import { turnedModel } from "./turningNew";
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
      ? "Click the part where it is to be cut: a level for a Pocket, double-click for the whole part, the outside for a Contour, round holes for Drilling. Shift adds, Ctrl takes away. Shift-drag in the drawing picks all in a box."
      : "Click shapes in the drawing, then choose what to make from them. A shape that has an inlay opens it; Shift-click selects it instead, for an operation. Shift-drag picks all in a box.";
  }
  return `${selection.length} shape${selection.length === 1 ? "" : "s"} selected. Choose what to make from ${selection.length === 1 ? "it" : "them"}:`;
}

/**
 * Whether a step's own file is one the stock's list checks against a part, and its own card is not: it has depths from a part, or what
 * it cuts lies over a part's box. A Facing is one with no shapes (it faces the whole stock), or whose rectangle, with its margin and
 * how far its tool reaches beyond that, lies over one.
 *
 * Not a lathe profile or a parting off, which have no shapes and no depths from a part: their own card is shown out of the list, and
 * says what the list finds of them against the part.
 */
export function needsStockCheck(project: Pick<Project, "steps" | "design"> & Partial<Pick<Project, "tools">>, stepId: string): boolean {
  const step = project.steps.find((s) => s.id === stepId);
  const design = project.design;
  if (!step || !design || (design.models?.length ?? 0) === 0) return false;
  if (isTied(step)) return true;
  const task = step.task;
  let box = boxOf(design.regions.filter((r) => step.regionIds.includes(r.id)));
  if (task.type === "facing") {
    if (step.regionIds.length === 0) return true;
    box = boxOnStock(design, step.regionIds);
    if (box) {
      const tool = project.tools?.find((t) => t.id === task.toolId);
      const past = task.stop === "past" ? (task.stopPast ?? 0) : 0;
      const beyond = facingMargin(project.steps, step) + (tool && task.stop !== "inside" ? tool.diameter / 2 + past : 0);
      box = [box[0] - beyond, box[1] - beyond, box[2] + beyond, box[3] + beyond];
    }
  }
  if (!box) return false;
  const [left, front, right, back] = box;
  return (design.models ?? []).some((m) => {
    const [x0, y0, x1, y1] = modelBox(m);
    return left < x1 && right > x0 && front < y1 && back > y0;
  });
}

/**
 * Whether a step's card, with its `own` file on it, points to the stock's list for the check against the part. Where the file was
 * itself shown out of the list (`fromList`), as every step's is where one turns the bar in its cuts, that card has the list's check:
 * then only where a part is not among those the check was made against (`against`), as one higher than the stock, with no room to
 * compare or with its file missing is not, and it is the step's own to turn or what the step cuts lies over a part.
 */
export function pointsToStockCheck(
  project: Parameters<typeof needsStockCheck>[0],
  stepId: string,
  own: { fromList?: boolean; against?: readonly { model: number }[] } | undefined,
): boolean {
  if (!own?.fromList) return needsStockCheck(project, stepId);
  const task = project.steps.find((s) => s.id === stepId)?.task;
  const checked = new Set((own.against ?? []).map((a) => a.model));
  const unchecked = (project.design?.models ?? []).filter((model) => !checked.has(model.id));
  if (!task || unchecked.length === 0) return false;
  return unchecked.some((model) => model.id === turnedModel(task)) || needsStockCheck(project, stepId);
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
