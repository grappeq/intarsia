// What an agent is told, and refused, of a bar on the 4th axis: how the material is held, the angle each step is cut at, the turns in a
// file, the core's refusals in its own words, and what the commands' descriptions add about it. No window here: commands.ts takes only
// the few lines that join it.

import { core } from "../core/client";
import type { Project, Step, StockTimeline } from "../core/types";
import { barAngle, isAxisTurn } from "../state/axisTurn";
import { heldAsked } from "../state/heldCache";
import type { Action } from "../state/store";
import { stepsBuiltIn } from "../model/built";
import { coreAngle } from "../model/slant";
import type { Host } from "./host";

export const isOnAxis = (project: Pick<Project, "base">): boolean => project.base.held === "axis";

/** Whether the step `id` is a turn on the axis: the machine makes it in a file, and it has none of its own. */
export function isTurnOnAxis(project: Project, id: string): boolean {
  const task = project.steps.find((s) => s.id === id)?.task;
  return task?.type === "turn" && isAxisTurn(task);
}

/** The core's words out of an error of a call: without the wrapping the call puts round them. */
export function coreWords(text: string): string {
  const inside = /^Internal error: bad project data \((.*)\)$/s.exec(text);
  return (inside ? inside[1] : text).replace(/ at line \d+ column \d+$/, "");
}

/** Why the core would not read the project with `steps` in place of its own, where it reads it as it is; null where it would. */
export async function coreRefuses(project: Project, steps: Step[]): Promise<string | null> {
  const read = (p: Project) =>
    core.call("projectToFile", p).then(
      () => null,
      (e: unknown) => coreWords(e instanceof Error ? e.message : String(e)),
    );
  const why = await read({ ...project, steps });
  return why && !(await read(project)) ? why : null;
}

/** For project_get: how the material is held, as the core says it, on the axis alone. The module's sizes are machine_get's. */
export async function holdingSaid(project: Project): Promise<{ holding?: Record<string, unknown>; holdingError?: string }> {
  if (!isOnAxis(project)) return {};
  try {
    const { module, ...holding } = await core.call("materialHeld", heldAsked(project));
    const jaws = await core.call("jawsOnBar", heldAsked(project));
    // What a tick is for is the page's to fill in (`jawsTick.ts`), not the agent's to pass.
    const { tickedFor: _tickedFor, ...said } = jaws ?? { tickedFor: null };
    return { holding: { ...holding, farEnd: module.farEnd.value, jaws: jaws && said } };
  } catch (e) {
    return { holdingError: coreWords(e instanceof Error ? e.message : String(e)) };
  }
}

/** For a step of a project on the axis: the angle the bar is at as it is cut (of a turn, once it is done). Nothing on the bed. */
export function axisStepSaid(step: Pick<Step, "id"> | undefined, project: Project): { angle?: number; turnsOnAxis?: true; turnsTo?: number } {
  if (!step || !isOnAxis(project)) return {};
  const at = project.steps.findIndex((s) => s.id === step.id);
  if (at < 0) return {};
  const task = project.steps[at].task;
  return { angle: barAngle(project.steps, at + 1), ...(task.type === "turn" && isAxisTurn(task) ? { turnsOnAxis: true, turnsTo: coreAngle(task.to) } : {}) };
}

/** The angles the bar is turned to in the file of `stepIds`, in order: it begins as the bar first lay, at 0. Nothing on the bed. */
export function turnsOfFile(project: Project, stepIds: readonly string[]): { turns?: number[] } {
  if (!isOnAxis(project)) return {};
  const turns: number[] = [];
  let at = 0;
  project.steps.forEach((step, index) => {
    if (!stepIds.includes(step.id) || step.task.type === "turn") return;
    const angle = barAngle(project.steps, index);
    if (angle !== at) turns.push((at = angle));
  });
  return { turns };
}

/** What is said of a turn on the axis that is asked for a file, or a run, of its own. */
export const axisTurnHasNoFile = (name: string): string => `"${name}" is a turn on the 4th axis: the machine makes it in the file of the steps after it, so it has no file of its own.`;

/**
 * The host with a change the store would not make answered as a refusal, in the store's line: the store keeps a project on the axis
 * readable by leaving it as it was with an error notice, which a command would else report as done.
 */
export function guarded(host: Host, refused: (why: string) => Error): Host {
  return {
    state: () => host.state(),
    preview: (action: Action) => host.preview(action),
    apply: (action: Action) => {
      const before = host.state();
      const next = host.preview(action);
      if (next.project === before.project && next.notice?.kind === "error" && next.notice !== before.notice) return Promise.reject(refused(next.notice.text));
      return host.apply(action);
    },
    ...(host.freshTools ? { freshTools: () => host.freshTools!() } : {}),
    ...(host.toolsSaved ? { toolsSaved: () => host.toolsSaved!() } : {}),
  };
}

/** The steps a taking of the stock made files of that are given out: a file that is not was made of nothing, and nothing is recorded. */
export function stepsGivenIn(result: Pick<StockTimeline, "steps" | "files" | "parts">): string[] {
  return stepsBuiltIn(result).filter(
    (id) => !result.files.some((f) => f.built?.notGivenOut && f.stepIds.includes(id)) && !result.parts.some((p) => p.stepId === id && p.built?.notGivenOut),
  );
}

/** What step_settings says of a turn for a bar on the axis: a turn to an angle, not the one by hand. */
export const turnSettings = (what: string, to: string, face: string) => ({
  type: "turn" as const,
  what,
  note: `The bar is turned on the 4th axis to task.to degrees, counted from how it first lay, any angle; one other than 0, 90, 180 and 270 is a slant. In place of task.to, task.face turns the bar so that a face is up: ${face} The machine makes the turn inside the file, with no tool; it is not done by hand and ends no file. With no task, step_add turns to the next quarter from where the bar is. Takes no shapes, no tools and no setup.`,
  defaults: { type: "turn" as const },
  optional: ["to"],
  settings: { to },
  setupUsed: [] as string[],
});

/** What the commands' descriptions say of the 4th axis, appended to each. */
export const AXIS_SAID = {
  project:
    " On the 4th axis (stock_set held: \"axis\") the material is a bar along X: `holding` says how it is held (bar rectangular or round, diameter of a round one, sweptDiameter, swingWarning, length, inChuck, sticksOut of the jaws, tailstock (its far end held), farEnd (what the machine has there: tailstock, chuck for a second chuck, or none), inFarChuck (how much of it is in the second chuck's jaws), the places no tool goes, noToolGoes, and jaws, null where the machine says jaws \"none\": how they stand on this bar (heldOn, readings a caliper is to find across them from their tips back (up to 4 mm less counts too), checked (readings within that were given for this very jaw, face and bar), mostIn, rangeWarning, and what each chuck sweeps from the tips back)), inChuck, sticksOut and inFarChuck null while not said, swingWarning null unless the bar sweeps more than the module is said to take; a round bar's thickness and height are its diameter; the stock has no origin (X0 is by the headstock, Y0 and Z0 are on the axis); each step says the `angle` the bar is at as it is cut (degrees from how it first lay), and its `lie` (in `sides` too) says that angle and, of a rectangular bar, the face up (\"at 90°, back face up\"); a round bar has no `up` or `front`; a turn says no `moves` or `ends`; a turn there is kind \"turn on the axis\" with `turnsTo`: the machine makes it inside the file, it is not done by hand and does not end a file. A part's shape seen at a slant says the `angle` the bar is at for it (key a30:...), and its place and size are on the page of the bar turned to that angle (X along the bar from its left end, Y to the back from the front of the bar as seen there), not on the drawing's; it has no from and to. These shapes are written by the call that makes the turn or changes the part or the bar. The module's sizes, the collet's and the housing's are machine_get's.",
  stockSet:
    " The material may be held on the 4th axis as a bar along X, whose length is width: held \"axis\" (or \"bed\"), bar \"rectangular\" (height deep, thickness thick) or \"round\" (diameter, which is its thickness and page depth; leave height out), sticksOut (how far the bar sticks out of the chuck's jaws, mm, measured with a rule; null takes it back), tailstock (the far end held by what the machine has there, its tailstock or a second chuck, or free), inFarChuck (how much of the bar the second chuck's jaws hold, mm from its far end; it has no default, 0 is allowed, null takes it back; with the far end held by a second chuck no step that cuts is built until it is said, and said with the far end free, or with no second chuck on the machine, it refuses those steps), and, unless the machine says jaws \"none\" (the jaws are typed or the default), heldOn (which face of them holds it, both chucks alike: tip, the usual way in, or reversed inner, outer or outermost; not named as the material goes on the axis, it is the only face that can hold the bar, else tip) and jawsChecked (what the user read with a caliper across the jaws, from their tips back: ask the user to measure and pass the numbers they give, never the ones the page works out by yourself; until each is within 4 mm under to 0.05 over the page's no step that cuts is built. They are ticked for the jaw there now, the face and the bar's size, and a change of any of those, however small, takes them back: how far a step stands out and how thick a jaw is too, though a caliper across the jaws shows neither, so ask the user to measure both with care). Held on the axis there is no work origin (one given with held \"bed\" is set). A change the core would not read (a turn by hand in the list, a bar too long) is refused in words and nothing is changed. A bar that sweeps more than the module's widestBar is taken, and its cutting steps warn of it. A new project's page is 150 mm deep: give the bar's own height, or a round bar, when it goes on the axis.",
  stepTurn:
    " On the 4th axis a turn is task.to, the angle the bar is turned to, counted from how it first lay, any angle. One that is not 0, 90, 180 or 270 is a slant: there only a facing of all of the bar, and a drilling or a pocket on a part's shapes seen at that angle, are built so far, what is cut there is checked against a part as it is seen from that angle, its places on the page of the bar turned so (a side left unchecked is in notChecked, whose says tells why: the part or the bar as seen from there was not at hand, or a step there could not be made, which it names), and a list with a slant says nothing of what is left between the sides, what still joins or the tabs held. Instead of to, task.face, the direction a face looks out to in the material as it first lay ([x, y, z]: x along the bar from the chuck, y to the back, z up), turns the bar so that face is up; one that leans along the bar is refused with the nearest angle, and nothing is changed. The machine makes it inside the file; it is not by hand. With no task it turns to the next quarter from where the bar is. A turn by hand is refused on the axis, and task.to on the bed. The answer of a turn there has no `ends` and no `moves`. On the axis an inlay, a glue-up, a sawing off and locating or pin holes have the core's line as their error and give no file.",
  build:
    " On the 4th axis: each step says the `angle` the bar is at, a file the angles it is turned to (`turns`); a file of more than one side says no `side` or `lie`; a turn on the axis is made by the machine in the file, so it ends no file. No move goes over what holds the bar (a chuck's jaws, the second chuck's, the tailstock), at any height: a facing of all of the bar is laid between those walls and warns how far short of each it stops. A step whose tool or collet would go over one, or whose spindle housing would hit one or pass too near, or with how far the axis lies below the collet not typed (machine_set axis.axisBelowTop: the only size with no default; the collet, the housing, the back and the jaws not typed are those measured on one Carvera Air), with jaws \"none\" and no sweep typed (axis.chuckDiameter, and for a second chuck axis.farChuckDiameter), without the caliper's readings of the jaws (stock_set jawsChecked), or without how far the bar sticks out or, with the far end held by a second chuck, how much of the bar it holds, or that says inFarChuck with the far end free or with no second chuck on the machine, or whose bar or chuck would hit the bed as it turns, has that line as its error, and no file. Each file's `before` begins with what is to be done at the Controller. A file takes the tool up and straight back behind the module before each change of tool and at its end. While the 4th axis has not been tried on the machine no file's text is given out: `notGivenOut` says so, and nothing is recorded as made of such a file.",
  stepBuild:
    " On the 4th axis a turn has no file of its own; a file whose text is not given out says so in `notGivenOut`, and nothing is recorded as made of it.",
  export:
    " On the 4th axis there is one file for all the sides, turning the bar by itself. While the 4th axis has not been tried on the machine nothing is written: each file is listed in `notGivenOut` with the core's line, its steps, the angles it is turned to (`turns`) and, where the file is a whole run of the list, its name; `files` is empty, and nothing is recorded as made.",
  render:
    " On the 4th axis a round bar has an underside from the start, at 0; a rectangular one only once it has been turned. In a list that turns to a slant, seenAtAngle looks at the stock with the bar turned to an angle a step has cut at by `at`; any other angle is refused. A board of a file at a slant is the core's size, or left out where it has none.",
  logRun: " On the 4th axis a file that is not given out cannot have been run: it is refused with the core's line.",
  move: " A turn on the 4th axis is not done by hand and ends no file.",
} as const;
