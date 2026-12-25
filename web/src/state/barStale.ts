// What a bar on the 4th axis still says of the chucks after the machine's settings changed under it: the far end changed, the jaws
// removed or changed. No change of the machine changes a project, so the bar's panel says what no longer fits in one line, with a button
// that puts it right and says what that leaves of the bar's length. Free of the window.

import type { Project } from "../core/types";
import { axisKept, barLength, setTailstock, type AxisResult } from "./axis";
import { farEndOf } from "./axisFarEnd";
import { barNumber, holdsAsJaws, setBarNumber } from "./barBetween";
import { fmt } from "./model";

export interface BarStale {
  line: string;
  button: string;
  put: (project: Project) => AxisResult;
}

/** `hold`: how much of the bar the jaws let in for the face on the bar now; null with no jaw typed, or not yet said. */
export function barStale(project: Project, hold: number | null): BarStale | null {
  if (project.base.held !== "axis") return null;
  const far = farEndOf(project.machine.axis);
  const { inFarChuck, tailstock } = project.base;
  const long = barLength(project);
  const stays = long === null ? "" : `: the bar stays ${fmt(long)} mm long`;
  if (far !== "chuck" && inFarChuck !== undefined) {
    const free = far === "none" && !!tailstock;
    return {
      line: `The bar still says ${fmt(inFarChuck)} mm are in a second chuck, and the machine has none.`,
      button: `${free ? "Clear it and free the far end" : "Clear it"}${stays}`,
      put: (p) => {
        const { inFarChuck: _gone, tailstock: was, ...base } = p.base;
        return axisKept(p, { ...p, base: was && !free ? { ...base, tailstock: true } : base });
      },
    };
  }
  if (far === "none" && tailstock) return { line: "The far end is said to be held, and the machine has nothing there.", button: `Free it${stays}`, put: (p) => setTailstock(p, false) };
  if (far === "chuck" && inFarChuck !== undefined && !tailstock)
    return { line: `${fmt(inFarChuck)} mm are said to be in the second chuck, and the far end is free.`, button: `Hold it in the second chuck${stays}`, put: (p) => setTailstock(p, true) };
  if (hold === null || holdsAsJaws(project, hold)) return null;
  const number = barNumber(project);
  // With no number yet, typing it says what is in the chucks.
  if (number === null) return null;
  const made = setBarNumber(project, number, hold);
  const then = "project" in made ? barLength(made.project) : null;
  return {
    line: `What is said to be in the chucks is not the ${fmt(hold)} mm the jaws let in.`,
    button: then === null ? "Put it so" : `Put it so: the bar becomes ${fmt(then)} mm long`,
    put: (p) => setBarNumber(p, number, hold),
  };
}

/** The bar with what the machine no longer has taken out, for a number typed anew on it; as it is where there is nothing to take out. */
export function mended(project: Project): Project {
  const made = barStale(project, null)?.put(project);
  return made && "project" in made ? made.project : project;
}

/** How much of the bar the second chuck holds, mm from its far end; `undefined` for not said. */
export function setInFarChuck(project: Project, value: number | undefined): AxisResult {
  if (project.base.held !== "axis") return { refused: "The stock is held on the bed." };
  const { inFarChuck: _was, ...base } = project.base;
  return axisKept(project, { ...project, base: value === undefined ? base : { ...base, inFarChuck: value } });
}
