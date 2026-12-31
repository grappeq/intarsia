// The words for a bar's one length, the material between the jaws: the same name in both panels and in the line before a run. What
// the bar's far end is on says which. Free of the window.

import type { Project } from "../core/types";
import { farEndOf } from "./axisFarEnd";
import { fmt } from "./model";

export type LengthName = "Between the jaws" | "Jaws to tailstock" | "Out of the jaws";

/** What holds the far end, as the core reads it: the machine's, where the bar is said to be held. */
export const heldBy = (project: Project): "chuck" | "tailstock" | "none" => (project.base.farEnd === undefined ? "none" : farEndOf(project.machine.axis));

export const inTwoChucks = (project: Project): boolean => farEndOf(project.machine.axis) === "chuck";

/** The name of the length of a bar held so. */
export function lengthName(project: Project): LengthName {
  const far = heldBy(project);
  return far === "chuck" ? "Between the jaws" : far === "tailstock" ? "Jaws to tailstock" : "Out of the jaws";
}

/** The field's label: the name, along X like the width beside it. */
export const lengthLabel = (project: Project): string => `${lengthName(project)} (X)`;

/** Under the field: from where to where it is measured. */
export function lengthWhat(project: Project): string {
  const far = heldBy(project);
  return far === "chuck" ? "Jaw tip to jaw tip." : far === "tailstock" ? "Jaws' tips to the bar's end on the tailstock." : "Jaws' tips to the bar's end.";
}

/** The line before a run: the length under the field's name. Null on the bed, and while it is not said. */
export function lengthLine(project: Project): string | null {
  const { design, base } = project;
  if (base.held !== "axis" || base.lengthNotSaid || !design) return null;
  return `${lengthName(project)}: ${fmt(design.width * design.scale)} mm`;
}

/** Said where a change that says no length changed the bar's (`lengthAsked`). */
export const TYPE_AGAIN = "Type the bar's length again.";

/** Said once as a project from before version 35 opens whose lathe profile cut a neck at a held far end. */
export const NECK_GONE = "A lathe profile cuts no neck now: a stem stays at the bar's far end. Add a Part off at the far end.";

/** Said once as a project from before version 32 with a bar in it opens. */
export const RECOUNTED = "The bar's length is now counted between the jaws.";
