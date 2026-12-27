// What the agent's commands know of the two steps that turn the bar as they cut, a lathe profile and a parting off: their fields, how
// one is added and changed, and what is read of its file. Their files are held back by the core, as every file that cuts while the
// bar turns. Free of the window and of the core; commands.ts takes only the calls.

import type { Built, LeftStanding, Project, Setup, Step, StepType } from "../core/types";
import { defaultInlay, insertAfter, STEP_LABELS } from "../state/model";
import { abovePartOff, insertAt } from "../model/newStepPlace";
import { isTurningType, newTurningStep, partRefused, turnedModel, type TurningType } from "../model/turningNew";

export { isTurningType };

/** The types an agent may add. */
export const STEP_TYPES = Object.keys(STEP_LABELS) as StepType[];

/** The settings a default of theirs does not have. */
export const TURNING_KEYS = { lathe: ["from", "to"], part_off: [] as string[] };

/** What of a step's setup they take. */
const TURNING_USES = "safeHeight and plungeClearance. The rest of a setup does not touch a cut made while the bar turns.";
export const TURNING_SETUP = { lathe: TURNING_USES, part_off: TURNING_USES };

const MODEL_NOTE = "The id of the part it turns, as project_get's models list gives it. step_add without it takes the only part of the drawing; with more than one, name it.";

const NOTES: Record<TurningType, Record<string, string>> = {
  lathe: {
    model: MODEL_NOTE,
    from: "Where the stretch turned begins, mm from the part's low end, the one towards the chuck, 0 to 100000. Absent, or null to take it away: the part's own end.",
    to: "Where the stretch ends, mm from the part's low end, 0 to 100000, more than from. Absent, or null: the part's far end.",
    clearingToolIds: "Flat end mills (tool ids) in the order they are used, each cutting only what those before it left. Default: the only flat end mill of the tool list, else none.",
    allowance: "What the roughing leaves for the finish, on radii and on shoulders, mm, 0 to 2. Default 0.2.",
    ridge: "The most the finish leaves standing on a cone or a dome, mm, 0.005 to 0.5. Default 0.02.",
    neck: "How thick the bar is left at the part's far end where something holds it there, mm across, 0.5 to 50. Default 2.",
  },
  part_off: {
    model: MODEL_NOTE,
    toolId: "A flat end mill (tool id). Default: the only flat end mill of the tool list, else none.",
    neck: "How thick the bar is left at the part's end face, mm across: 0 cuts right through, else 0.5 to 50. Default 2.",
  },
};

const WHAT: Record<TurningType, string> = {
  lathe: "turns a part's outline with flat end mills, the bar turning as they cut",
  part_off: "cuts a part off the bar at its low end, the one by the chuck, with a flat end mill as the bar turns",
};

/** A step's type as step_settings tells it. The defaults leave out `model`, which has none: it is the part's. */
export function turningSettings(type: TurningType) {
  const { model: _model, type: _type, ...defaults } = defaultInlay(type) as unknown as Record<string, unknown>;
  return { type, what: STEP_LABELS[type], note: `It ${WHAT[type]}. Only with the stock a bar on the 4th axis; it holds no shapes.`, defaults: { type, ...defaults }, optional: TURNING_KEYS[type], settings: NOTES[type], setupUsed: TURNING_USES };
}

const fields = (type: TurningType) => Object.entries(NOTES[type]).map(([key, note]) => `task.${key}: ${note}`).join(" ");

/** What step_add says of the two, after what it says of every other type. */
export const TURNING_ADD_SAID = ` Two more types turn the bar as they cut, only where the stock is a bar on the 4th axis (stock_set held: "axis"), with no shapes (shapeIds is refused) but a part of the drawing, task.model. lathe ${WHAT.lathe}: ${fields("lathe")} part_off ${WHAT.part_off}: ${fields("part_off")} A lathe profile goes to the end of the list, or after \`after\`; a parting off goes last unless \`after\` names a place, and nothing can cut a part after its parting off. So where the list ends in a parting off, a new step of any other type goes just above it, unless \`after\` names a place; the answer's \`placed\` then says so. No file with either step in it is given out yet: a cut while the bar turns has not been tried on the machine. They are built and simulated all the same.`;

/** What step_update says of them. */
export const TURNING_UPDATE_SAID = " A lathe profile or a parting off takes the task fields step_settings names (model, from, to, clearingToolIds, allowance, ridge, neck; toolId and neck of a parting off), from and to null for the part's own end; it takes no shapes. Another task.model on a lathe profile takes all of that part: from and to are the part's own ends again, unless the call names them.";

/** What step_build says of a turned step's result. */
export const TURNING_BUILD_SAID = " A file of a lathe profile or a parting off is not given out (notGivenOut says why) but is made and simulated, and says what else it came to: leftStanding, the places of the part's outline where the mills leave more than the part (from and to, mm from the part's low end; deep, the most out from the axis, mm; groove true where it lies between two walls too close for the mills; neck true where the neck covers the part); parted, how the part hangs after a parting off (model, neck in mm across, 0 where it is free, and at, mm along the bar from the first jaws' tips); slowest, how fast the material furthest out goes in the slowest cut, as a share of the row's feed.";

/**
 * Where step_add puts a step that would go to `index` (undefined: the end, or after the step named): with no step named and a
 * parting off at the end of the list, above that. A turn's `index` is always asked at the end.
 */
export function placeAbove(steps: readonly Step[], type: StepType, index: number | undefined, after: string | undefined): number | undefined {
  if (after !== undefined) return index;
  const last = index ?? steps.length;
  const above = abovePartOff(steps, type, last);
  return above < last ? above : index;
}

/** The list with `step` put where step_add puts it. */
export function listWith(steps: Step[], step: Step, index: number | undefined, after: string | undefined): Step[] {
  if (index !== undefined) return insertAt(steps, index, step);
  return after === undefined ? [...steps, step] : insertAfter(steps, after, step);
}

/** What step_add answers of a step put above the parting off the list ends in; nothing where it went where it always goes. */
export function placedAboveSaid(steps: readonly Step[], added: Step, index: number | undefined, after: unknown): { placed?: string } {
  if (after !== undefined || index === undefined || added.task.type === "part_off") return {};
  const below = steps[index];
  return below?.task.type === "part_off" && abovePartOff(steps, added.task.type, steps.length) === index ? { placed: `just above "${below.name}": the list ends in a parting off, and nothing cuts a part after it` } : {};
}

/**
 * The step of a type step_add was asked for that turns the bar: of the part named in task.model or of the only one, with the only
 * flat end mill left to commands.ts to choose. `refused` makes the error.
 */
export function turningAdded(type: TurningType, input: { shapeIds?: number[]; task?: { model?: unknown } }, project: Project, setup: Setup, refused: (why: string) => Error): Step {
  if (input.shapeIds && input.shapeIds.length > 0) throw refused(`A ${STEP_LABELS[type].toLowerCase()} turns a part and holds no shapes: leave shapeIds out, and name the part in task.model.`);
  const made = newTurningStep(type, project, setup, input.task?.model);
  if ("refused" in made) throw refused(made.refused);
  return made.step;
}

/** A step as a command leaves it: a turning one holds no shapes and names a part that is in the drawing. Any other is as it was. */
export function turningChecked(step: Step, project: Project, refused: (why: string) => Error): Step {
  const model = turnedModel(step.task);
  if (model === null) return step;
  if (step.regionIds.length > 0) throw refused(`A ${STEP_LABELS[step.task.type].toLowerCase()} turns a part and holds no shapes: leave shapeIds out, and name the part in task.model.`);
  const why = partRefused(project, model);
  if (why) throw refused(why);
  return step;
}

/** A turning step, which the core reads before it is added: its numbers out of range are refused in the core's words. */
export async function turningRead(step: Step, listed: (step: Step) => Step[], project: Project, reads: (project: Project, steps: Step[]) => Promise<string | null>, refused: (why: string) => Error): Promise<Step> {
  if (!isTurningType(step.task.type)) return step;
  const why = await reads(project, listed(step));
  if (why) throw refused(why);
  return step;
}

const r3 = (n: number) => Math.round(n * 1000) / 1000;

const standing = (place: LeftStanding) => ({ from: r3(place.from), to: r3(place.to), deep: r3(place.deep), groove: place.groove, ...(place.neck ? { neck: true } : {}) });

/** What a made file of a turning step says besides what every file says. Nothing of any other. */
export function turningBuiltSaid(built: Built) {
  return {
    ...(built.leftStanding && built.leftStanding.length > 0 ? { leftStanding: built.leftStanding.map(standing) } : {}),
    ...(built.parted && built.parted.length > 0 ? { parted: built.parted.map((p) => ({ model: p.model, neck: r3(p.neck), at: r3(p.at) })) } : {}),
    ...(typeof built.slowest === "number" ? { slowest: r3(built.slowest) } : {}),
  };
}
