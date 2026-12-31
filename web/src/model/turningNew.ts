// A new step that turns the bar as it cuts, a lathe profile, grooves, a thread or a parting off: which part it is of, what it starts with and where in
// the list it goes, for the page's panel and for an agent's command alike. Free of the window and of the core.

import type { PartOffStep, PlacedModel, Project, Setup, Step, Task } from "../core/types";
import { heldBy } from "../state/barWords";
import { newStep } from "../state/model";
import { partWords, type Named } from "./partName";

export type TurningType = "lathe" | "grooves" | "bar_thread" | "part_off";

export const isTurningType = (type: string): type is TurningType => type === "lathe" || type === "grooves" || type === "bar_thread" || type === "part_off";

/** The part a step turns as it cuts, or null for every other step. */
export const turnedModel = (task: Task): number | null => (task.type === "lathe" || task.type === "part_off" || task.type === "grooves" || task.type === "bar_thread" ? task.model : null);

/**
 * A step's task `after` a change that `named` these settings. A lathe profile's stretch is the part's own: given another part, it
 * takes all of it, but for an end the change names, as the panel's choice of a part does.
 * Picked faces are the part's own too: given another part, none are picked unless the change names them.
 */
export function stretchForPart(before: Task, after: Task, named: object): Task {
  // Picked grooves are the part's own.
  if (after.type === "grooves" && before.type === "grooves" && after.model !== before.model && !("picked" in named)) return { ...after, picked: [] };
  // A drawn thread and a stretch are the part's own too.
  if (after.type === "bar_thread" && before.type === "bar_thread" && after.model !== before.model) {
    const { drawn, from, to, ...rest } = after;
    return { ...rest, ...("drawn" in named && drawn !== undefined ? { drawn } : {}), ...("from" in named && from !== undefined ? { from } : {}), ...("to" in named && to !== undefined ? { to } : {}) };
  }
  if (after.type !== "lathe" || before.type !== "lathe" || after.model === before.model) return after;
  const { from, to, ...rest } = after;
  // Picked faces are of the other part: none are picked of this one.
  if (rest.faces && !("faces" in named)) rest.faces = { ...rest.faces, picked: [] };
  return { ...rest, ...("from" in named && from !== undefined ? { from } : {}), ...("to" in named && to !== undefined ? { to } : {}) };
}

/** An end of a part in the bar: the one by the chuck, or the one towards the bar's far end. */
export type PartEnd = "chuck" | "far";

export const endOf = (task: Pick<PartOffStep, "end">): PartEnd => task.end ?? "chuck";

/** Whether something holds the bar's far end, which a parting off at the part's far end needs (`far_end_held` of the core). */
export const farHeld = (project: Pick<Project, "base" | "machine">): boolean => heldBy(project as Project) !== "none";

/** The core's line for a parting off at the far end where nothing holds the bar there (`NOTHING_AT_THE_FAR_END`). */
export const NOTHING_AT_THE_FAR_END = "Nothing holds the bar's far end, so there is nothing to part this end off from: a lathe profile turns the bar past it away. Hold the bar's far end, or part off at the end by the chuck.";

/** The neck a parting off is given where the one it had cannot be at the end by the chuck and nothing holds the far end, mm. */
const DEFAULT_NECK = 2;

/**
 * What choosing an end changes of a parting off, for the panel and an agent alike; `held`: whether something would hold the part
 * once it is cut there. A neck below 0 is for the far end alone: by the chuck it becomes 0. Where nothing holds the part, a neck of 0
 * or below becomes the default, since a cut right through would leave it loose.
 */
export function partEndChange(task: Pick<PartOffStep, "neck">, end: PartEnd, held: boolean): { end: "far" | undefined; neck: number } {
  if (end === "far") return { end: "far", neck: task.neck };
  return { end: undefined, neck: !held && task.neck <= 0 ? DEFAULT_NECK : Math.max(task.neck, 0) };
}

/** The end a new parting off of part `model` begins at: the far one where only the one by the chuck has one already and the far end is held. */
function freeEnd(steps: readonly Step[], model: number, held: boolean): PartEnd {
  const ends = steps.flatMap((step) => (!step.suppressed && step.task?.type === "part_off" && step.task.model === model ? [endOf(step.task)] : []));
  return held && ends.includes("chuck") && !ends.includes("far") ? "far" : "chuck";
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
 * A new lathe profile, step of grooves, thread on the bar or parting off of the part named, or of the only one, with the core's defaults and no mill chosen; refused
 * with the stock on the bed. A parting off is at the end `end` names, else at the one still free (`freeEnd`), and goes at the end of
 * the list, one at the far end above the same part's by the chuck. A profile where no place is named goes at the end too, unless the
 * list ends in a parting off: then just above it (`abovePartOff`).
 */
export function newTurningStep(type: TurningType, project: Pick<Project, "design" | "steps" | "base" | "machine">, setup: Setup, named?: unknown, end?: unknown): { step: Step } | { refused: string } {
  if (project.base.held !== "axis") return { refused: NEEDS_THE_AXIS };
  const part = turningPart(project, named);
  if ("refused" in part) return part;
  const step = newStep(type, [], project.steps, setup);
  const task = { ...step.task, model: part.model } as Task;
  // An end that is neither word is refused by the command that named it.
  const at = end === "far" || end === "chuck" ? end : freeEnd(project.steps, part.model, farHeld(project));
  if (task.type === "part_off" && at === "far") task.end = "far";
  return { step: { ...step, task } };
}
