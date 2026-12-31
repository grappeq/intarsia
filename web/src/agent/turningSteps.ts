// What the agent's commands know of the steps that turn the bar as they cut, a lathe profile, grooves and a parting off: their fields, how
// one is added and changed, and what is read of its file. Free of the window and of the core; commands.ts takes only the calls.

import type { Built, LeftStanding, Project, Setup, Step, StepType, Tool } from "../core/types";
import { defaultInlay, insertAfter, STEP_LABELS } from "../state/model";
import { grooveMills } from "../model/grooves";
import { STANDARDS } from "../model/threads";
import { FLANKS } from "../model/barThread";
import { abovePartOff, farPartOf, insertAt } from "../model/newStepPlace";
import { holdsAtTheChuck } from "../model/partEnds";
import { endOf, farHeld, isTurningType, NOTHING_AT_THE_FAR_END, newTurningStep, partEndChange, partRefused, turnedModel, type TurningType } from "../model/turningNew";

export { isTurningType };

/** The types an agent may add. */
export const STEP_TYPES = Object.keys(STEP_LABELS) as StepType[];

/** The settings a default of theirs does not have. */
export const TURNING_KEYS = { lathe: ["from", "to", "faces"], grooves: ["twice"], part_off: ["end"], bar_thread: ["drawn", "from", "to", "twice"] };

/** What of a step's setup they take. */
const TURNING_USES = "safeHeight and plungeClearance. The rest of a setup does not touch a cut made while the bar turns.";
const GROOVES_USES = "safeHeight, plungeClearance and the ramp angle, which is the angle a mill goes into the material at.";
export const TURNING_SETUP = { lathe: TURNING_USES, grooves: GROOVES_USES, part_off: TURNING_USES, bar_thread: GROOVES_USES };

const MODEL_NOTE = "The id of the part it turns, as project_get's models list gives it. step_add without it takes the only part of the drawing; with more than one, name it.";

const FACES_NOTE =
  'Cut these faces of the part alone, the bar turned only as far as they need; null turns the part all round again. An object: picked, the ids of faces as model_faces lists them, in place of those picked (never first, count, area or middle); addAllAlike true, which then adds every face alike the one picked last (same kind, size and distance from the axis); moves, "along" (default: the bar held still in every cut); or "round" (the bar rocking as it cuts over curved faces; flat faces and hollows are still cut along; it can take several times as long). What is left out stays. With faces, from and to are not used, and ridge starts at 0.005 unless you set one.';

/** What a thread on the bar's settings mean. No size here is one of an M3 or an M6, which reads as G-code. */
const THREAD_NOTES: Record<string, string> = {
  peg: "The id of a peg as model_faces lists them: from and to become its ends, the step is by its numbers, and unless the call gives size, diameter or pitch the step takes the thread the list offers for the peg (of the table the size is from now, else the first that has one). Not with from, to or drawn.",
  from: "Where the thread begins and ends, mm from the part's low end, the one towards the chuck, 0 to 100000, from under to: a peg's ends, or shorter. Given by peg or typed; null takes it away.",
  drawn: "The id of a thread drawn on the part, as model_faces lists them: it is cut as it is drawn, and size, diameter, pitch, hand, starts, fit, from, to and peg are not taken; thinner is. null goes back to a thread by its numbers.",
  size: `A thread of the tables by name, as "M8×1.25" ("M8x1.25" will do), "M10×1.5", "#10-32" or "1/4-20": it sets diameter and pitch. The tables: ${STANDARDS.map((s) => s.label).join(", ")}. Or type diameter and pitch.`,
  diameter: "The thread's outer diameter by its name, mm, 1 to 30.",
  pitch: "mm, 0.2 to 4, and under half the diameter.",
  hand: '"right" (default) or "left".',
  starts: "Grooves side by side, 1 (default) to 8.",
  fit: '"as_bought" (default): as thin as a bought screw, so that a bought nut goes on. "exact": the table\'s own numbers, nothing off.',
  thinner: "Cut this much thinner besides, mm across, -0.2 to 0.5. Default 0.",
  toolId: "A V-bit (tool id) of 60° or sharper, its tip flat a quarter of the pitch at most, as wide as the groove at the crest or wider. Default: the only V-bit of 60° or sharper in the tool list, whatever its tip and width, else none.",
  ridge: "The most left standing between passes side by side, mm, 0.005 to 0.5. Default 0.02.",
  twice: "true runs the last pass of each way twice.",
};

const NOTES: Record<TurningType, Record<string, string>> = {
  bar_thread: { model: MODEL_NOTE, ...THREAD_NOTES },
  lathe: {
    model: MODEL_NOTE,
    from: "Where the stretch turned begins, mm from the part's low end, the one towards the chuck, 0 to 100000. Absent, or null to take it away: the part's own end.",
    to: "Where the stretch ends, mm from the part's low end, 0 to 100000, more than from. Absent, or null: the part's far end.",
    clearingToolIds: "Flat end mills (tool ids) in the order they are used, each cutting only what those before it left. Default: the only flat end mill of the tool list, else none.",
    allowance: "What the roughing leaves for the finish, on radii and on shoulders, mm, 0 to 2. Default 0.2.",
    ridge: "The most the finish leaves standing on a cone or a dome, or on a picked curved face, mm, 0.005 to 0.5. Default 0.02, and 0.005 with picked faces.",
    faces: FACES_NOTE,
  },
  grooves: {
    model: MODEL_NOTE,
    picked: "Ids of grooves as model_faces lists them, all of one kind, in place of those picked. That list may not be complete.",
    addAllAlike: "true then adds every groove of the same kind as the one picked last.",
    clearingToolIds: "Flat end mills, ball end mills and V-bits (tool ids) in the order they are used, each cutting only what those before it left. Default: the only one of these in the tool list, else none.",
    ridge: "The most left standing between ways side by side, mm, 0.005 to 0.5. Default 0.02.",
    twice: "true runs the last pass of each way twice.",
  },
  part_off: {
    model: MODEL_NOTE,
    toolId: "A flat end mill (tool id). Default: the only flat end mill of the tool list, else none.",
    neck: "How thick the bar is left at the part's end face, mm across: 0.5 to 50, or 0, which cuts right through (by the chuck only where the bar's far end is held and no step above cuts the bar through further out). With end \"far\" also below 0 to -1: right through, the tip as many mm past the bar's axis. Default 2.",
    end: 'Which end of the part: "chuck", the one by the chuck (left out of the step), or "far", the one towards the bar\'s far end, only where something holds the bar there. The far end is parted first. step_add without it takes the far end where the part has a parting off by the chuck and none there, else the one by the chuck. A change to "chuck" makes a neck below 0 into 0, or a neck of 0 or below into 2 where nothing would hold the part (the far end free, or the bar cut through further out by a step above), unless neck is named.',
  },
};

const WHAT: Record<TurningType, string> = {
  bar_thread: "cuts an outside thread on a peg of a part with a V cutter, the bar turning as it goes",
  lathe: "turns a part's outline with flat end mills, the bar turning as they cut",
  grooves: "cuts picked grooves of a part with flat, ball or V-bit mills, the bar turning as they go along; each groove whole, never deeper than it is",
  part_off: "cuts a part off the bar at one of its ends, by the chuck or the far one, with a flat end mill as the bar turns",
};

/** A step's type as step_settings tells it. The defaults leave out `model`, which has none: it is the part's. */
export function turningSettings(type: TurningType) {
  const { model: _model, type: _type, ...defaults } = defaultInlay(type) as unknown as Record<string, unknown>;
  return { type, what: STEP_LABELS[type], note: `It ${WHAT[type]}. Only with the stock a bar on the 4th axis; it holds no shapes.`, defaults: { type, ...defaults }, optional: TURNING_KEYS[type], settings: NOTES[type], setupUsed: TURNING_SETUP[type] };
}

const fields = (type: TurningType) => Object.entries(NOTES[type]).map(([key, note]) => `task.${key}: ${note}`).join(" ");

/** What step_add says of these, after what it says of every other type. */
export const TURNING_ADD_SAID = ` Four more types turn the bar as they cut, only where the stock is a bar on the 4th axis (stock_set held: "axis"), with no shapes (shapeIds is refused) but a part of the drawing, task.model. lathe ${WHAT.lathe}: ${fields("lathe")} grooves ${WHAT.grooves}: ${fields("grooves")} bar_thread (Thread on the bar) ${WHAT.bar_thread}: ${fields("bar_thread")} part_off ${WHAT.part_off}: ${fields("part_off")} A lathe profile, grooves or a thread on the bar go to the end of the list, or after \`after\`; a parting off goes last, one at the far end above the same part's parting off by the chuck, unless \`after\` names a place; nothing can cut a part after its parting off by the chuck. A lathe profile cuts no neck: at a held far end it leaves a stem, which a part_off step with end \"far\" cuts. So where the list ends in a parting off, a new step of any other type goes just above it, unless \`after\` names a place; the answer's \`placed\` then says so. A cut while the bar turns has not been tried on the machine: tell the user so with the file, and to run it in air first, then on scrap.`;

/** What step_update says of them. */
export const TURNING_UPDATE_SAID = " A lathe profile or a parting off takes the task fields step_settings names (model, from, to, clearingToolIds, allowance, ridge; faces; toolId, neck and end of a parting off), from and to null for the part's own end; it takes no shapes. step_update moves no step: the far end of a part is parted first, so after giving a parting off the other end, the far one may have to be put above the one by the chuck of the same part with step_move. Another task.model on a lathe profile takes all of that part: from and to are the part's own ends again, unless the call names them. Grooves take model, picked, addAllAlike, clearingToolIds, ridge and twice; another task.model starts with none picked. A thread on the bar takes model, peg, from, to, drawn, size, diameter, pitch, hand, starts, fit, thinner, toolId, ridge and twice, as step_add; another task.model starts with no peg or drawn thread.";

/** What step_build says of a turned step's result. */
export const TURNING_BUILD_SAID = " A file of a lathe profile, grooves, a thread on the bar or a parting off also says what it came to: leftStanding, the places of the part's outline where the mills leave more than the part (from and to, mm from the part's low end; deep, the most out from the axis, mm; groove true where it lies between two walls too close for the mills; neck true where the neck covers the part); parted, how the part hangs after a parting off (model, neck in mm across, 0 where it is cut through, at, mm along the bar from the first jaws' tips, and end \"far\" for the far end; no end means the one by the chuck); slowest, how fast the material furthest out goes in the slowest cut, as a share of the row's feed; barTurns, of picked faces, how far the bar turns at each place (faces that touch and are cut in one go), in degrees (360 or more: all the way round; 0: held still, as for a flat face, though it is turned between places). Its time is minutes.";

/**
 * Where step_add puts a step that would go to `index` (undefined: the end, or after the step named): with no step named and a
 * parting off at the end of the list, above that. A turn's `index` is always asked at the end.
 */
export function placeAbove(steps: readonly Step[], type: StepType, index: number | undefined, after: string | undefined, task?: Step["task"]): number | undefined {
  if (after !== undefined) return index;
  const last = index ?? steps.length;
  const above = abovePartOff(steps, type, last, farPartOf(task));
  return above < last ? above : index;
}

const noShapes = (type: StepType) => `${type === "grooves" ? "A step of grooves" : `A ${STEP_LABELS[type].toLowerCase()}`} turns a part and holds no shapes: leave shapeIds out, and name the part in task.model.`;

/** The list with `step` put where step_add puts it. */
export function listWith(steps: Step[], step: Step, index: number | undefined, after: string | undefined): Step[] {
  if (index !== undefined) return insertAt(steps, index, step);
  return after === undefined ? [...steps, step] : insertAfter(steps, after, step);
}

/** What step_add answers of a step put above the parting off the list ends in; nothing where it went where it always goes. */
export function placedAboveSaid(steps: readonly Step[], added: Step, index: number | undefined, after: unknown): { placed?: string } {
  if (after !== undefined || index === undefined) return {};
  const below = steps[index];
  if (below?.task.type !== "part_off" || abovePartOff(steps, added.task.type, steps.length, farPartOf(added.task)) !== index) return {};
  if (added.task.type !== "part_off") return { placed: `just above "${below.name}": the list ends in a parting off, and nothing cuts a part after it` };
  return farPartOf(added.task) === undefined ? {} : { placed: `just above "${below.name}": the far end of a part is parted first` };
}

/**
 * The step of a type step_add was asked for that turns the bar: of the part named in task.model or of the only one. Grooves get the
 * only mill that can cut one, as by the button; the only flat end mill of the others is commands.ts's to choose. `refused` makes the error.
 */
export function turningAdded(type: TurningType, input: { shapeIds?: number[]; task?: { model?: unknown; end?: unknown } }, project: Project, setup: Setup, tools: readonly Tool[], refused: (why: string) => Error): Step {
  if (input.shapeIds && input.shapeIds.length > 0) throw refused(noShapes(type));
  const made = newTurningStep(type, project, setup, input.task?.model, input.task?.end);
  if ("refused" in made) throw refused(made.refused);
  // The page does not let the far end be chosen where nothing holds it.
  if (type === "part_off" && input.task?.end === "far" && !farHeld(project)) throw refused(NOTHING_AT_THE_FAR_END);
  const task = made.step.task;
  const mills = grooveMills(tools);
  if (task.type === "grooves" && mills.length === 1) task.clearingToolIds = [mills[0].id];
  // A thread takes the only V that can cut one, as by the button.
  const vees = tools.filter((t) => t.kind === "v_bit" && (t.tipAngle ?? 90) <= FLANKS);
  if (task.type === "bar_thread" && vees.length === 1) task.toolId = vees[0].id;
  return made.step;
}

/**
 * A parting off's settings as a change leaves them: its end kept as the file keeps it, "far" or left out; and a neck the change did
 * not name follows the end as the panel's choice of it does (`partEndChange`). Any other task is as it was.
 */
export function partEndAsSaid(step: Step, after: Step["task"], named: object, project: Project, refused: (why: string) => Error): Step["task"] {
  const before = step.task;
  if (after.type !== "part_off" || before.type !== "part_off") return after;
  const said = after.end as unknown;
  if (said !== undefined && said !== "far" && said !== "chuck") throw refused('task.end must be "chuck" or "far".');
  if ("end" in named && said === "far" && before.end !== "far" && !farHeld(project)) throw refused(NOTHING_AT_THE_FAR_END);
  const { end, ...task } = after;
  const to = end === "far" ? "far" : "chuck";
  // Of the list as it is: a command moves no step.
  const held = () => (to === "far" ? farHeld(project) : holdsAtTheChuck({ ...project, steps: project.steps.map((s) => (s.id === step.id ? { ...s, task: after } : s)) }, step.id));
  const changes = "end" in named && !("neck" in named) && to !== endOf(before);
  const change = changes ? partEndChange(task, to, held()) : { end: to === "far" ? ("far" as const) : undefined, neck: task.neck };
  return { ...task, neck: change.neck, ...(change.end ? { end: change.end } : {}) };
}

/** A step as a command leaves it: a turning one holds no shapes and names a part that is in the drawing. Any other is as it was. */
export function turningChecked(step: Step, project: Project, refused: (why: string) => Error): Step {
  const model = turnedModel(step.task);
  if (model === null) return step;
  if (step.regionIds.length > 0) throw refused(noShapes(step.task.type));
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
    ...(built.parted && built.parted.length > 0 ? { parted: built.parted.map((p) => ({ model: p.model, neck: r3(p.neck), at: r3(p.at), ...(p.end ? { end: p.end } : {}) })) } : {}),
    ...(typeof built.slowest === "number" ? { slowest: r3(built.slowest) } : {}),
    ...(built.barTurns && built.barTurns.length > 0 ? { barTurns: built.barTurns.map(r3) } : {}),
  };
}
