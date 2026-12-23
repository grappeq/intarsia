// What the core is asked for the sides of a list, and the key the answer is kept under. At a slant the page works no size out: the
// drawing goes with the question, so that the core says how large the bar is as it lies, and the answer is asked anew when the bar's
// size changes. Free of the window and of the core.

import type { Project } from "../core/types";
import { hasSlantTurn } from "../model/slant";
import { sidesKey } from "./turn";

export type SidesProject = Pick<Project, "steps" | "design" | "base">;

/** The key of the answer: `sidesKey` of the steps, and for a list with a slant the bar's size and shape. Empty where the core is not asked. */
export function sidesAskedKey(project: SidesProject): string {
  const key = sidesKey(project.steps);
  const { design, base } = project;
  if (key === "" || !design || !hasSlantTurn(project)) return key;
  return `${key}#${design.width * design.scale},${design.height * design.scale},${base.thickness},${base.bar ?? "rectangular"}`;
}

/** The project `stepSides` is given: without the drawing, which the sides do not read but for the size at a slant. */
export const sidesQuestion = (project: Project): Project => (project.design && hasSlantTurn(project) ? project : { ...project, design: null });
