// A bar on the 4th axis in the project: how the material is held, the bar, and the turns on the axis. Each operation gives the project
// with the change, or says in one line why it is not made: the page never makes a project the core refuses to read
// (`axis/refused.rs`, `validate`), and `axisKept` holds every other change of a project to the same. Free of the window.

import type { BarShape, Material, Project, Step, TurnStep } from "../core/types";
import { coreAngle } from "../model/slant";
import { farEndOf, farEndRefusal, inFarChuckRefusal } from "./axisFarEnd";
import { heldInJawsRefusal, jawsRefusal, travelRefusal } from "./axisJaws";
import { barAngle, isAxisTurn, nextQuarter } from "./axisTurn";
import { AXIS_DEFAULTS, axisSizeRefusal, type AxisSize } from "./machineAxis";
import { fmt, newId } from "./model";
import { newTurn, newTurnName } from "./turnPanel";

export type AxisResult = { project: Project } | { refused: string };

/** How far apart two lengths of the bar may be and still be one, mm, as the core has it. */
const SAME = 0.001;

const HAND_TURN = "The list has a turn by hand: take it out before the bar goes on the axis.";
const AXIS_TURN = "The list turns the bar on the axis: take those turns out before it goes on the bed.";
const ON_BED = "The stock is held on the bed.";

const onAxis = (project: Project): boolean => project.base.held === "axis";

/** The bar's length, mm: the page's width. Null with no drawing. */
export const barLength = (project: Project): number | null => (project.design ? project.design.width * project.design.scale : null);

/** How far the bar sticks out of the jaws, mm: null where it is not said, or with no drawing. Never 0 for what is not said. */
export function sticksOut(project: Project): number | null {
  const length = barLength(project);
  const held = project.base.inChuck;
  return length === null || held === undefined ? null : Math.round((length - held) * 1000) / 1000;
}

/**
 * Why the core would refuse to read the project for how it is held, in one line; null where it would not. Mirrors the core's
 * `axis::validate`: the kinds of the turns, the module's ranges, and the bar's length and the stretches in the jaws. How wide the bar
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
  const { inChuck, bar, thickness } = project.base;
  if (inChuck !== undefined && !(Number.isFinite(inChuck) && inChuck >= 0)) return "The bar cannot stick out further than it is long.";
  const jaws = heldInJawsRefusal(project.base);
  if (jaws) return jaws;
  if (!project.design) return inFarChuckRefusal(project.base, null, farEndOf(project.machine.axis));
  const long = project.design.width * project.design.scale;
  const deep = project.design.height * project.design.scale;
  if (inChuck !== undefined && inChuck >= long) return `Nothing of the bar would stick out of the jaws: ${fmt(inChuck)} mm of it are in them and it is ${fmt(long)} mm long.`;
  const longest = project.machine.axis?.longestBar ?? AXIS_DEFAULTS.longestBar;
  if (long > longest + SAME) return `The bar is ${fmt(long)} mm long: the 4th axis takes ${fmt(longest)} mm at most.`;
  if (bar === "round" && Math.abs(deep - thickness) > SAME) return "A round bar's page is as deep as its diameter.";
  return inFarChuckRefusal(project.base, long, farEndOf(project.machine.axis));
}

/** A round bar's page made as deep as its diameter; the project itself where it is, or where the bar is not round. */
function roundPage(project: Project): Project {
  const { design, base } = project;
  if (!design || !onAxis(project) || base.bar !== "round" || Math.abs(design.height * design.scale - base.thickness) <= 1e-9) return project;
  return { ...project, design: { ...design, height: base.thickness / design.scale } };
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
 * Holds the material on the bed or on the axis. To the axis the bar is rectangular, and nothing is said of the jaws or the tailstock;
 * to the bed `bar`, `inChuck`, `tailstock`, `inFarChuck`, `heldOn` and `jawsChecked` are dropped. The page's size stays. Turns are never converted: a list with turns of the
 * other kind is refused.
 */
export function holdOn(project: Project, held: "bed" | "axis"): AxisResult {
  if ((project.base.held === "axis") === (held === "axis")) return { project };
  if (held === "axis") return made({ ...project, base: { ...project.base, held: "axis" } });
  const { held: _held, bar: _bar, inChuck: _inChuck, tailstock: _tailstock, inFarChuck: _inFarChuck, heldOn: _heldOn, jawsChecked: _jawsChecked, ...base } = project.base;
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
 * Says how far the bar sticks out of the jaws, mm, kept as `inChuck`, the length less that; `undefined` leaves it not said. A later
 * change of the length keeps `inChuck`, as the core does, so what sticks out changes with it.
 */
export function setSticksOut(project: Project, out: number | undefined): AxisResult {
  if (!onAxis(project)) return { refused: ON_BED };
  const { inChuck: _was, ...base } = project.base;
  if (out === undefined) return made({ ...project, base });
  const length = barLength(project);
  if (length === null) return { refused: "There is no drawing yet: the bar has no length." };
  if (!(Number.isFinite(out) && out > 0)) return { refused: "Nothing of the bar would stick out of the jaws." };
  if (out > length + SAME) return { refused: `The bar is ${fmt(length)} mm long: no more than that sticks out.` };
  return made({ ...project, base: { ...base, inChuck: Math.max(0, Math.round((length - out) * 1000) / 1000) } });
}

/** Puts the bar's far end on what the machine has there, or leaves it free. */
export function setTailstock(project: Project, on: boolean): AxisResult {
  if (!onAxis(project)) return { refused: ON_BED };
  const { tailstock: _was, ...base } = project.base;
  return made({ ...project, base: on ? { ...base, tailstock: true } : base });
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
