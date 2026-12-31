// Which end a parting off is at, chosen on a step that is in the list: what it does to the step's neck and to where the step stands,
// and whether anything holds the part once the end by the chuck is cut right through. Free of the window and of the core.

import type { Project, Step } from "../core/types";
import { abovePartOff, insertAt } from "./newStepPlace";
import { lengthAlong } from "./turnedParts";
import { endOf, farHeld, partEndChange, type PartEnd } from "./turningNew";

/**
 * Whether a step above `stepId`, not suppressed, cuts the bar through at a far end further out than the low end of this step's part,
 * of the same part or of another along the bar: the bar's far end then holds nothing of this part. As the core refuses it
 * (`cut_off` of `part_off.rs`). A step with no mill cuts nothing.
 */
export function cutThroughAbove(project: Pick<Project, "design" | "steps">, stepId: string): boolean {
  const models = project.design?.models ?? [];
  const at = project.steps.findIndex((step) => step.id === stepId);
  const own = project.steps[at]?.task;
  const low = own?.type === "part_off" ? models.find((m) => m.id === own.model)?.at[0] : undefined;
  if (low === undefined) return false;
  return project.steps.slice(0, at).some(({ task, suppressed }) => {
    if (suppressed || task.type !== "part_off" || task.end !== "far" || task.neck > 0 || !task.toolId) return false;
    const other = models.find((m) => m.id === task.model);
    return !!other && other.at[0] + lengthAlong(other) > low;
  });
}

/** Whether the bar's far end holds the part of step `stepId` once that is parted off by the chuck. */
export const holdsAtTheChuck = (project: Pick<Project, "design" | "steps" | "base" | "machine">, stepId: string): boolean => farHeld(project) && !cutThroughAbove(project, stepId);

/**
 * The list with `end` chosen on the parting off `stepId`, as the panel does it, in one change. The far end of a part is parted first:
 * a step that becomes the far one goes just above the same part's by the chuck where that stands above it, as a new one would; one
 * that becomes the chuck's goes just below the same part's far one where that stands below it. Else it stays where it is.
 */
export function endChosen(project: Project, stepId: string, end: PartEnd): Step[] {
  const at = project.steps.findIndex((step) => step.id === stepId);
  const step = project.steps[at];
  if (step?.task.type !== "part_off" || endOf(step.task) === end) return project.steps;
  const { model } = step.task;
  const rest = project.steps.filter((one) => one !== step);
  let to = at;
  if (end === "far") to = abovePartOff(rest, "part_off", at, model);
  else {
    const far = rest.map((s) => s.task.type === "part_off" && s.task.model === model && s.task.end === "far").lastIndexOf(true);
    if (far >= at) to = far + 1;
  }
  const ended = { ...step, task: { ...step.task, end: end === "far" ? ("far" as const) : undefined } };
  const listed = insertAt(rest, to, ended);
  const change = partEndChange(step.task, end, end === "far" ? farHeld(project) : holdsAtTheChuck({ ...project, steps: listed }, stepId));
  return listed.map((one) => (one === ended ? { ...step, task: { ...step.task, ...change } } : one));
}
