// A bar on the 4th axis in the project: how the material is held, the bar, and the turns on the axis. Each operation gives the project
// with the change, or says in one line why it is not made: the page never makes a project the core refuses to read
// (`axis/refused.rs`, `validate`), and `axisKept` holds every other change of a project to the same. Free of the window.

import type { BarShape, HeldOn, Material, Project, Step, TurnStep } from "../core/types";
import { coreAngle } from "../model/slant";
import { farEndOf, farEndRefusal } from "./axisFarEnd";
import { heldInJawsRefusal, jawsRefusal, jawsTakeIn, travelRefusal } from "./axisJaws";
import { barAngle, isAxisTurn, nextQuarter } from "./axisTurn";
import { AXIS_DEFAULTS, axisSizeRefusal, type AxisSize } from "./machineAxis";
import { lengthName } from "./barWords";
import { fmt, newId } from "./model";
import { newTurn, newTurnName } from "./turnPanel";

export type AxisResult = { project: Project } | { refused: string };

/** How far apart two lengths of the bar may be and still be one, mm, as the core has it. */
export const SAME = 0.001;

const HAND_TURN = "The list has a turn by hand: take it out before the bar goes on the axis.";
const AXIS_TURN = "The list turns the bar on the axis: take those turns out before it goes on the bed.";
const ON_BED = "The stock is held on the bed.";

const onAxis = (project: Project): boolean => project.base.held === "axis";

/** The bar's length, mm: the page's width, the material between the jaws (from the first jaws' tips to what holds the far end, or to
 * the bar's end where that is free). While `base.lengthNotSaid` stands it is the page's alone. Null with no drawing. */
export const barLength = (project: Project): number | null => (project.design ? project.design.width * project.design.scale : null);

/** Whether the bar's far end is in a second chuck: said to be held, and the machine has one there. */
const inSecondChuck = (project: Project): boolean => project.base.farEnd !== undefined && farEndOf(project.machine.axis) === "chuck";

/** What the jaws take in past their tips at both ends together, mm, as the core counts it towards the longest bar (`axis/grips.rs`):
 * nothing while the length is not said, and nothing where it is not known. */
export function jawsBoth(project: Project): number {
  if (project.base.lengthNotSaid) return 0;
  return (jawsTakeIn(project.machine.axis, project.base.heldOn ?? "tip") ?? 0) * (inSecondChuck(project) ? 2 : 1);
}

/**
 * Why the core would refuse to read the project for how it is held, in one line; null where it would not. Mirrors the core's
 * `axis::validate`: the kinds of the turns, the module's ranges, and the bar's length with what the jaws take in. How wide the bar
 * is refuses nothing: past the module's `widestBar` the core warns of it.
 */
export function axisRefusal(project: Project): string | null {
  for (const [key, value] of Object.entries(project.machine.axis ?? {})) {
    const why = value === undefined ? null : key === "farEnd" ? farEndRefusal(value) : key === "jaws" ? (value === "none" ? null : jawsRefusal(value)) : axisSizeRefusal(key as AxisSize, value);
    if (why) return why;
  }
  const apart = travelRefusal(project.machine.axis);
  if (apart) return apart;
  const axis = onAxis(project);
  for (const step of project.steps) if (step.task?.type === "turn" && isAxisTurn(step.task) !== axis) return axis ? HAND_TURN : AXIS_TURN;
  if (!axis) return null;
  const { bar, thickness } = project.base;
  const jaws = heldInJawsRefusal(project.base);
  if (jaws) return jaws;
  if (!project.design) return null;
  const long = project.design.width * project.design.scale;
  const deep = project.design.height * project.design.scale;
  const longest = project.machine.axis?.longestBar ?? AXIS_DEFAULTS.longestBar;
  const grips = jawsBoth(project);
  if (long + grips > longest + SAME) {
    const taken = grips > 0 ? ` and ${fmt(long + grips)} mm with what the jaws take in` : "";
    return `The bar is ${fmt(long)} mm ${lengthName(project).toLowerCase()}${taken}: the 4th axis takes ${fmt(longest)} mm at most.`;
  }
  if (bar === "round" && Math.abs(deep - thickness) > SAME) return "A round bar's page is as deep as its diameter.";
  return null;
}

/** A round bar's page made as deep as its diameter; the project itself where it is, or where the bar is not round. */
function roundPage(project: Project): Project {
  const { design, base } = project;
  if (!design || !onAxis(project) || base.bar !== "round" || Math.abs(design.height * design.scale - base.thickness) <= 1e-9) return project;
  return { ...project, design: { ...design, height: base.thickness / design.scale } };
}

/**
 * A change that says no length, held to it: where the project was a bar and is one, and its length is not what it was, the length is
 * to be said again. A length is measured with a rule, and with a second chuck it is what keeps the bit off that chuck's jaws: a
 * drawing replaced, a stock made larger or a drawing scaled never makes a page's width a measured length. The changes that do say one
 * (`setBarLength`, a Fit, an undo or redo, opening a project) do not come this way.
 */
export function lengthAsked(before: Project, after: Project): Project {
  if (!onAxis(before) || !onAxis(after) || after.base.lengthNotSaid) return after;
  const [was, now] = [barLength(before), barLength(after)];
  if (now === null || (was !== null && Math.abs(now - was) <= SAME)) return after;
  return { ...after, base: { ...after.base, lengthNotSaid: true } };
}

/**
 * A change of a project, as the store keeps it on the axis: a round bar's page follows its diameter, and a change that would leave a
 * project the core refuses to read is refused. A project that was so already is let through, so that it can be mended.
 */
export function axisKept(before: Project, after: Project): AxisResult {
  const project = roundPage(after);
  const why = axisRefusal(project);
  return why && !axisRefusal(before) ? { refused: why } : { project };
}

/**
 * The project with its page sized anew (`width`, `height`: of the drawing; `thickness`: of the stock), as the store would keep it, or
 * why it would not.
 */
export function sized(project: Project, size: { width?: number; height?: number; thickness?: number }): AxisResult {
  const { thickness, ...page } = size;
  return axisKept(project, {
    ...project,
    design: project.design ? { ...project.design, ...page } : project.design,
    base: thickness === undefined ? project.base : { ...project.base, thickness },
  });
}

const ROUND_PAGE = "A round bar's page is as deep as its diameter.";

/**
 * "Make the stock large enough" for drawn shapes that reach to `box` (their x0, y0, x1, y1, of the drawing): the page's new size, or
 * why there is none that would hold them: a round bar's page cannot be made deeper, and a bar is at most as long as the module takes.
 */
export function largerStock(project: Project, box: readonly [number, number, number, number]): { size: { width: number; height: number } } | { why: string } {
  const design = project.design;
  if (!design) return { why: "There is no drawing yet." };
  const size = { width: Math.max(design.width, Math.ceil(box[2])), height: Math.max(design.height, Math.ceil(box[3])) };
  const tried = sized(project, size);
  if ("refused" in tried) return { why: tried.refused };
  const made = tried.project.design!;
  return made.width < box[2] - 1e-6 || made.height < box[3] - 1e-6 ? { why: ROUND_PAGE } : { size };
}

/** A changed project, or why the core would refuse it. */
function made(project: Project): AxisResult {
  const why = axisRefusal(project);
  return why ? { refused: why } : { project };
}

/**
 * Holds the material on the bed or on the axis. To the axis the bar is rectangular and its length is still to be said, whatever the
 * page's width is; on a machine with a second chuck its far end is in it. To the bed `bar`, `farEnd`, `lengthNotSaid` and `heldOn` are
 * dropped. The page's size stays. Turns are never converted: a list with turns of the other kind is refused.
 */
export function holdOn(project: Project, held: "bed" | "axis"): AxisResult {
  if ((project.base.held === "axis") === (held === "axis")) return { project };
  if (held === "axis") {
    const second = farEndOf(project.machine.axis) === "chuck";
    return made({ ...project, base: { ...project.base, held: "axis", lengthNotSaid: true, ...(second ? { farEnd: "chuck" as const } : {}) } });
  }
  const { held: _held, bar: _bar, farEnd: _farEnd, lengthNotSaid: _said, heldOn: _heldOn, ...base } = project.base;
  return made({ ...project, base });
}

/** Makes the bar rectangular or round. Round, the page becomes as deep as the diameter, which is the thickness. */
export function setBarShape(project: Project, shape: BarShape): AxisResult {
  if (!onAxis(project)) return { refused: ON_BED };
  const { bar: _was, ...base } = project.base;
  return made(roundPage({ ...project, base: shape === "round" ? { ...base, bar: "round" } : base }));
}

/** Sets a round bar's diameter, mm: the thickness, and the page's depth with it. */
export function setBarDiameter(project: Project, diameter: number): AxisResult {
  if (!onAxis(project) || project.base.bar !== "round") return { refused: "Only a round bar has a diameter." };
  if (!(Number.isFinite(diameter) && diameter > 0)) return { refused: "A diameter is more than 0 mm." };
  return made(roundPage({ ...project, base: { ...project.base, thickness: diameter } }));
}

/**
 * Says how long the bar is between the jaws, mm (to the tailstock, or out of the jaws): the page's width, and `lengthNotSaid` goes.
 * The one way both panels write it. The far end is made what the machine has there: in a second chuck where it has one, on the
 * tailstock where the bar was said to be held, free where it has nothing. `undefined` leaves the length to be said, the width as it is.
 */
export function setBarLength(project: Project, value: number | undefined): AxisResult {
  if (!onAxis(project)) return { refused: ON_BED };
  if (value === undefined) return axisKept(project, { ...project, base: { ...project.base, lengthNotSaid: true } });
  const design = project.design;
  if (!design) return { refused: "There is no drawing yet: the bar has no length." };
  if (!(Number.isFinite(value) && value > 0)) return { refused: `More than 0 mm of the bar must be ${lengthName(project).toLowerCase()}.` };
  const { lengthNotSaid: _said, farEnd, ...base } = project.base;
  const has = farEndOf(project.machine.axis);
  const far = has === "chuck" ? "chuck" : farEnd && has === "tailstock" ? "tailstock" : undefined;
  return axisKept(project, { ...project, design: { ...design, width: value / design.scale }, base: far ? { ...base, farEnd: far } : base });
}

/**
 * Puts the bar's far end on what the machine has there, its tailstock or a second chuck, or leaves it free. Where a second chuck comes
 * or goes the length is to be said again, having been measured to something else, and also where a free end is put on the tailstock: the
 * jaws may have been turned round while it was free, which marks nothing then. From the tailstock to a free end it stays.
 */
export function setFarEnd(project: Project, held: boolean): AxisResult {
  if (!onAxis(project)) return { refused: ON_BED };
  const { farEnd: was, ...base } = project.base;
  const farEnd = held ? (farEndOf(project.machine.axis) === "chuck" ? "chuck" : "tailstock") : undefined;
  if (farEnd === was) return { project };
  const again = farEnd !== undefined || was === "chuck";
  return axisKept(project, { ...project, base: { ...base, ...(farEnd ? { farEnd } : {}), ...(again ? { lengthNotSaid: true } : {}) } });
}

/**
 * Puts the jaws' face `on` on the bar. No shape moves and the page's width stays; with the far end held the length is to be said again
 * (`faceCounts`). The face it has already changes nothing.
 */
export function setFace(project: Project, on: HeldOn): AxisResult {
  if (!onAxis(project)) return { refused: ON_BED };
  if ((project.base.heldOn ?? "tip") === on) return { project };
  const { heldOn: _was, ...rest } = project.base;
  const base = on === "tip" ? rest : { ...rest, heldOn: on };
  return axisKept(project, { ...project, base: faceCounts(project) ? { ...base, lengthNotSaid: true } : base });
}

/**
 * Whether the face of the jaws that holds the bar says anything of its length: with the far end held, by a second chuck or a
 * tailstock. The bar goes further into the jaws one way round than the other, so the same bar is then another length between the
 * jaws. A free end keeps the length typed. The one place this rule is.
 */
const faceCounts = (project: Project): boolean => onAxis(project) && project.base.farEnd !== undefined;

/** Whether a change ends the set-up of the bar (`setUpKey`), or turns its jaws round where that counts. */
export const newSetUp = (before: Project, after: Project): boolean =>
  setUpKey(before) !== setUpKey(after) || ((before.base.heldOn ?? "tip") !== (after.base.heldOn ?? "tip") && (faceCounts(before) || faceCounts(after)));

/**
 * What a set-up of the bar is told by: whether it is on the axis, what its far end is on, and whether the machine has a second chuck. A set-up ends as this changes, and stays ended when it changes back: the store counts them.
 */
export const setUpKey = (project: Project): string =>
  [onAxis(project), project.base.farEnd ?? "free", farEndOf(project.machine?.axis) === "chuck"].join();

/**
 * A bar's base after an undo or redo brought `then`'s drawing back to `now`. Where that changes the length, it is said only if `then`
 * had it said and is of the same set-up (`sameSetUp`): an undo never makes a page's width a measured length. Where the length stays,
 * so does what is said of it.
 */
export function lengthAfterUndo(now: Project, then: Project, sameSetUp: boolean): Project["base"] {
  if (!onAxis(now) || !then.design || barLength(now) === barLength(then)) return now.base;
  const { lengthNotSaid: _was, ...base } = now.base;
  return then.base.lengthNotSaid || !sameSetUp ? { ...base, lengthNotSaid: true } : base;
}

/** A new turn on the axis, to the next quarter from where the bar is at the end of the list, by the name no turn has yet. */
export function newAxisTurn(steps: readonly Step[], material: Material = "hardwood"): Step {
  return { id: newId(), name: newTurnName(steps), material, regionIds: [], task: { type: "turn", to: nextQuarter(barAngle(steps)) } };
}

/** The turn a new one is in this project: on the axis to an angle, on the bed by hand. */
export const addedTurn = (project: Project): Step => (onAxis(project) ? newAxisTurn(project.steps, project.base.material) : newTurn(project.steps, project.base.material));

/** Sets the angle a turn on the axis turns to: any angle, kept as the core keeps it. */
export function turnTo(project: Project, stepId: string, to: number): AxisResult {
  if (!onAxis(project)) return { refused: ON_BED };
  if (!Number.isFinite(to)) return { refused: "An angle is a number of degrees." };
  const step = project.steps.find((s) => s.id === stepId);
  if (step?.task.type !== "turn") return { refused: "That step is no turn." };
  const task: TurnStep = { type: "turn", to: coreAngle(to) };
  return made({ ...project, steps: project.steps.map((s) => (s.id === stepId ? { ...s, task } : s)) });
}
