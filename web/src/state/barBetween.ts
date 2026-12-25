// The bar's one number once the chucks' jaws are typed, and the fields the core reads it from. With two chucks it is the material
// between the jaws' tips; otherwise what sticks out of the jaws. How much of the bar is in a chuck is what the jaws let in, as the core
// says it (`jawsOnBar`): reversed, up to the step the bar's end stands on; the usual way, up to the chuck's face. The bar's length is
// the number and what is in each chuck. Free of the window.

import type { HeldOn, JawsOnBar, Project } from "../core/types";
import { axisKept, barLength, type AxisResult } from "./axis";
import { farEndOf } from "./axisFarEnd";

const to3 = (v: number): number => Math.round(v * 1000) / 1000;
const SAME = 0.001;

export const inTwoChucks = (project: Project): boolean => farEndOf(project.machine.axis) === "chuck";

/** How far under what is worked out a caliper's reading still counts, mm: the core's `MOST_UNDER`, held against it by `jawsSpan.test.ts`. */
export const MOST_UNDER = 4;

/** What a caliper is to read at each stretch, as the span the core counts: "44.4 to 48.4, 61.2 to 65.2". */
export const readingSpans = (readings: readonly number[]): string => {
  const mm = (v: number) => String(Math.round(v * 100) / 100);
  return readings.map((r) => `${mm(Math.max(0, r - MOST_UNDER))} to ${mm(r)}`).join(", ");
};

/** How much of the bar the jaws let in from their tips, mm; null where the core does not say, as for a face the jaw does not have. */
export function holdDepth(jaws: JawsOnBar | null | undefined): number | null {
  if (!jaws) return null;
  return jaws.mostIn ?? jaws.chuck?.at(-1)?.from ?? null;
}

/** The one number as the project holds it: null where what is in a chuck is not said, or there is no drawing. */
export function barNumber(project: Project): number | null {
  const long = barLength(project);
  const { inChuck, inFarChuck, tailstock } = project.base;
  if (long === null || inChuck === undefined) return null;
  if (!inTwoChucks(project)) return to3(long - inChuck);
  return inFarChuck === undefined || !tailstock ? null : to3(long - inChuck - inFarChuck);
}

/** Whether what is said to be in the chucks is what the jaws let in now; true too where nothing is said. */
export function holdsAsJaws(project: Project, hold: number): boolean {
  const { inChuck, inFarChuck } = project.base;
  const same = (v: number | undefined) => v === undefined || Math.abs(v - hold) <= SAME;
  return same(inChuck) && (!inTwoChucks(project) || same(inFarChuck));
}

/** The bar with `between` mm free of the chucks and `hold` mm in each that holds it, or why it is not made. */
export function setBarNumber(project: Project, value: number | undefined, hold: number): AxisResult {
  const design = project.design;
  if (project.base.held !== "axis") return { refused: "The stock is held on the bed." };
  if (value === undefined) {
    const { inChuck: _in, inFarChuck: _far, ...base } = project.base;
    return axisKept(project, { ...project, base });
  }
  if (!design) return { refused: "There is no drawing yet: the bar has no length." };
  if (!(Number.isFinite(value) && value > 0)) return { refused: "More than 0 mm of the bar must be out of the jaws." };
  const two = inTwoChucks(project);
  const long = to3(value + hold * (two ? 2 : 1));
  const { inChuck: _in, inFarChuck: _far, ...base } = project.base;
  return axisKept(project, {
    ...project,
    design: { ...design, width: long / design.scale },
    base: { ...base, inChuck: to3(hold), ...(two ? { inFarChuck: to3(hold), tailstock: true } : {}) },
  });
}

/**
 * Puts the jaws' face `on` on the bar. The number is kept and what is in each chuck follows that face, `hold`; with no number yet only
 * the face changes.
 */
export function setFace(project: Project, on: HeldOn, hold: number | null): AxisResult {
  if (project.base.held !== "axis") return { refused: "The stock is held on the bed." };
  const number = barNumber(project);
  const { heldOn: _was, ...base } = project.base;
  const faced = { ...project, base: on === "tip" ? base : { ...base, heldOn: on } };
  if (number === null || hold === null) return axisKept(project, faced);
  // Judged from the project as it was: the face and the lengths change together.
  const made = setBarNumber(faced, number, hold);
  return "refused" in made ? made : axisKept(project, made.project);
}

/** The caliper's readings ticked for the bar as the core says it (`jaws.tickedFor`), or the tick taken off. */
export function setTick(project: Project, jaws: JawsOnBar, ticked: boolean): Project {
  const { jawsChecked: _was, ...base } = project.base;
  if (!ticked) return { ...project, base };
  if (!jaws.readings || !jaws.tickedFor) return project;
  return { ...project, base: { ...base, jawsChecked: { readings: jaws.readings, of: jaws.tickedFor } } };
}

/** The change a tap on the tick's box makes. The box is read at once: the store runs the update later, when the box is as before. */
export function tickAction(jaws: JawsOnBar, box: { checked: boolean }): { type: "updateProject"; update: (project: Project) => Project } {
  const ticked = box.checked;
  return { type: "updateProject", update: (project) => setTick(project, jaws, ticked) };
}
