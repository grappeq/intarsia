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
    // What the jaws take in is for drawing the bar's held ends alone: nothing counts it, and an agent is not told it.
    const { module, jawsGrip: _drawn, farEnd: setUpOn, ...holding } = await core.call("materialHeld", heldAsked(project));
    const jaws = await core.call("jawsOnBar", heldAsked(project));
    return { holding: { ...holding, tailstock: !!setUpOn, setUpOn: setUpOn ?? null, farEnd: module.farEnd.value, jaws } };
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
    " On the 4th axis (stock_set held: \"axis\") the material is a bar along X, and X 0 is at the first chuck's jaws' tips: `holding` says how it is held (bar rectangular or round, diameter of a round one, sweptDiameter, swingWarning, length (the bar's one length, mm, also stock.width: the material between the jaws with a second chuck, from the jaws' tips to the bar's end on the tailstock, or out of the jaws to its end; nothing counts what the jaws hold), lengthNotSaid (true: nobody has said it, `length` is the page's alone and no step is cut; ask the user to measure it, and give it as stock_set width), tailstock (the far end held), setUpOn (what it was held by when its length was said: tailstock, chuck or null), farEnd (what the machine has there now: tailstock, chuck for a second chuck, or none), the places no tool goes, noToolGoes, and jaws, null where the machine says jaws \"none\": how they stand on this bar (heldOn, readings (what a caliper should read across them from their tips back, for the person to compare with their chuck), gripsAt, gripped and steps (how the jaw stands there, for a picture), mostIn, rangeWarning, and what each chuck sweeps from the tips back)), swingWarning null unless the bar sweeps more than the module is said to take; a round bar's thickness and height are its diameter; the stock has no origin (X0 is by the headstock, Y0 and Z0 are on the axis); each step says the `angle` the bar is at as it is cut (degrees from how it first lay), and its `lie` (in `sides` too) says that angle and, of a rectangular bar, the face up (\"at 90°, back face up\"); a round bar has no `up` or `front`; a turn says no `moves` or `ends`; a turn there is kind \"turn on the axis\" with `turnsTo`: the machine makes it inside the file, it is not done by hand and does not end a file. A part's shape seen at a slant says the `angle` the bar is at for it (key a30:...), and its place and size are on the page of the bar turned to that angle (X along the bar from the first jaws' tips, Y to the back from the front of the bar as seen there), not on the drawing's; it has no from and to. These shapes are written by the call that makes the turn or changes the part or the bar. The module's sizes, the collet's and the housing's are machine_get's.",
  stockSet:
    " The material may be held on the 4th axis as a bar along X: held \"axis\" (or \"bed\"), bar \"rectangular\" (height deep, thickness thick) or \"round\" (diameter, which is its thickness and page depth; leave height out), width (the bar's one length, mm, measured with a rule by the user: between the jaws' tips with a second chuck, from the jaws' tips to the bar's end on the tailstock, or out of the jaws to its end; nothing counts what the jaws hold, and X 0 is at the first jaws' tips; null for not said, and no step is cut until it is said), tailstock (the far end held by what the machine has there, its tailstock or a second chuck, true, or free, false; with a second chuck a bar whose length is given is held in it, so false with width is refused), and, unless the machine says jaws \"none\" (the jaws are typed or the default), heldOn (which face of them holds it, both chucks alike: tip, the usual way in, or reversed inner, outer or outermost; not named as the material goes on the axis, it is the only face that can hold the bar, else tip). A change of the length that gives no width (a drawing replaced or scaled, another chuck) leaves it to be said again (holding.lengthNotSaid): never fill it in from the page's width. Another heldOn keeps the length, though the bar goes further into the jaws one way round than the other: ask the person to measure it again and give width. fitToShapes fits it (a round bar's length alone), leaving at a jaw or a tailstock the margin or what the widest bit needs, and answers `fit`, what changed. A fit never says a length longer than the one said: where the shapes need more, or none was said, holding.lengthNotSaid stays and `fit` says how much they need, for the person to measure and give as width. `holding.jaws.readings` is what a caliper should read across the jaws from their tips back, for the person to compare with their chuck: nothing of it is given back, and no step waits on it. A little less is usual, as the grips are hollow; more means the jaws stand out further than counted, and their sizes (machine_set axis.jaws) are to be checked. Held on the axis there is no work origin (one given with held \"bed\" is set). A change the core would not read (a turn by hand in the list, a bar too long) is refused in words and nothing is changed. A bar that sweeps more than the module's widestBar is taken, and its cutting steps warn of it. A new project's page is 150 mm deep: give the bar's own height, or a round bar, when it goes on the axis.",
  stepTurn:
    " On the 4th axis a turn is task.to, the angle the bar is turned to, counted from how it first lay, any angle. One that is not 0, 90, 180 or 270 is a slant: there only a facing of all of the bar, and a drilling or a pocket on a part's shapes seen at that angle, are built so far, what is cut there is checked against a part as it is seen from that angle, its places on the page of the bar turned so (a side left unchecked is in notChecked, whose says tells why: the part or the bar as seen from there was not at hand, or a step there could not be made, which it names), and a list with a slant says nothing of what is left between the sides, what still joins or the tabs held. Instead of to, task.face, the direction a face looks out to in the material as it first lay ([x, y, z]: x along the bar from the first chuck, y to the back, z up), turns the bar so that face is up; one that leans along the bar is refused with the nearest angle, and nothing is changed. The machine makes it inside the file; it is not by hand. With no task it turns to the next quarter from where the bar is. A turn by hand is refused on the axis, and task.to on the bed. The answer of a turn there has no `ends` and no `moves`. On the axis an inlay, a glue-up, a sawing off and locating or pin holes have the core's line as their error and give no file.",
  build:
    " On the 4th axis: each step says the `angle` the bar is at, a file the angles it is turned to (`turns`); a file of more than one side says no `side` or `lie`; a turn on the axis is made by the machine in the file, so it ends no file. No move goes over what holds the bar (a chuck's jaws, the second chuck's, the tailstock), at any height: a facing of all of the bar is laid between those walls and warns how far short of each it stops. A step whose tool or collet would go over one, or whose spindle housing would hit one or pass too near, with jaws \"none\" and no sweep typed (axis.chuckDiameter, and for a second chuck axis.farChuckDiameter), or without the bar's length said (holding.lengthNotSaid), or of a bar set up in a second chuck where the machine has none now or the other way round, has that line as its error, and no file. Each file's `before` begins with what is to be done at the Controller. Before each change of tool and the end a file goes straight back at its height of travel and lifts behind the module (before its first tool it lifts, then goes back); after a change it goes along the back, to that height, then out. A file that cuts while the bar turns, or turns no A, is not given out: `notGivenOut` says why, and nothing is recorded as made of it.",
  stepBuild:
    " On the 4th axis a turn has no file of its own; a file that cuts while the bar turns, or turns no A, is not given out: `notGivenOut` says why, and nothing is recorded as made of it.",
  export:
    " On the 4th axis there is one file for all the sides, turning the bar by itself. Each file in `made` says the angles it is turned to (`turns`). A file that cuts while the bar turns, or turns no A, is not written: it is listed in `notGivenOut` with the core's line, and nothing is recorded as made of it.",
  render:
    " On the 4th axis a round bar has an underside from the start, at 0; a rectangular one only once it has been turned. In a list that turns to a slant, seenAtAngle looks at the stock with the bar turned to an angle a step has cut at by `at`; any other angle is refused. A board of a file at a slant is the core's size, or left out where it has none.",
  logRun: " On the 4th axis a file that is not given out cannot have been run: it is refused with the core's line.",
  move: " A turn on the 4th axis is not done by hand and ends no file.",
} as const;
