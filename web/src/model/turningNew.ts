// A new step that turns the bar as it cuts, a lathe profile, grooves or a parting off: which part it is of, what it starts with and where in
// the list it goes, for the page's panel and for an agent's command alike. Free of the window and of the core.

import type { PlacedModel, Project, Setup, Step, Task } from "../core/types";
import { newStep } from "../state/model";
import { partWords, type Named } from "./partName";

export type TurningType = "lathe" | "grooves" | "part_off";

export const isTurningType = (type: string): type is TurningType => type === "lathe" || type === "grooves" || type === "part_off";

/** The part a step turns as it cuts, or null for every other step. */
export const turnedModel = (task: Task): number | null => (task.type === "lathe" || task.type === "part_off" || task.type === "grooves" ? task.model : null);

/**
 * A step's task `after` a change that `named` these settings. A lathe profile's stretch is the part's own: given another part, it
 * takes all of it, but for an end the change names, as the panel's choice of a part does.
 * Picked faces are the part's own too: given another part, none are picked unless the change names them.
 */
export function stretchForPart(before: Task, after: Task, named: object): Task {
  // Picked grooves are the part's own.
  if (after.type === "grooves" && before.type === "grooves" && after.model !== before.model && !("picked" in named)) return { ...after, picked: [] };
  if (after.type !== "lathe" || before.type !== "lathe" || after.model === before.model) return after;
  const { from, to, ...rest } = after;
  // Picked faces are of the other part: none are picked of this one.
  if (rest.faces && !("faces" in named)) rest.faces = { ...rest.faces, picked: [] };
  return { ...rest, ...("from" in named && from !== undefined ? { from } : {}), ...("to" in named && to !== undefined ? { to } : {}) };
}

/** The core's line for such a step with the stock on the bed (`NEEDS_THE_AXIS`). */
export const NEEDS_THE_AXIS = "This step turns the bar as it cuts, and the stock is held on the bed: hold it on the 4th axis.";

const partsOfProject = (project: Pick<Project, "design">): PlacedModel[] => project.design?.models ?? [];

/** The parts of the drawing by id and name, for a refusal. */
const listed = (models: PlacedModel[]) => models.map((m) => `${m.id} ("${partWords(models as Named[], m.id, m.name)}")`).join(", ");

/** Why `named` is no part of the drawing, or null where it is one. */
export function partRefused(project: Pick<Project, "design">, named: unknown): string | null {
  const models = partsOfProject(project);
  if (models.some((m) => m.id === named)) return null;
  return `task.model is the id of a part of the drawing: ${JSON.stringify(named)} is none. ${models.length > 0 ? `The parts: ${listed(models)}.` : "The drawing has no part."}`;
}

/** The part a new step is of: the one named, else the only one in the drawing. */
export function turningPart(project: Pick<Project, "design">, named?: unknown): { model: number } | { refused: string } {
  const models = partsOfProject(project);
  if (named !== undefined) {
    const refused = partRefused(project, named);
    return refused ? { refused } : { model: named as number };
  }
  if (models.length === 1) return { model: models[0].id };
  if (models.length === 0) return { refused: "This step turns a part, and the drawing has none: bring a STEP or STL part in first." };
  return { refused: `The drawing has ${models.length} parts: name the one to turn with task.model. The parts: ${listed(models)}.` };
}

/**
 * A new lathe profile, step of grooves or parting off of the part named, or of the only one, with the core's defaults and no mill chosen; refused
 * with the stock on the bed. A parting off goes at the end of the list, and so does a profile where no place is named, unless the list
 * ends in a parting off: then just above it (`abovePartOff`).
 */
export function newTurningStep(type: TurningType, project: Pick<Project, "design" | "steps" | "base">, setup: Setup, named?: unknown): { step: Step } | { refused: string } {
  if (project.base.held !== "axis") return { refused: NEEDS_THE_AXIS };
  const part = turningPart(project, named);
  if ("refused" in part) return part;
  const step = newStep(type, [], project.steps, setup);
  return { step: { ...step, task: { ...step.task, model: part.model } as Task } };
}
