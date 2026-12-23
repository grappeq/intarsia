// Which faces of the material the list brings up, from the turns of the list alone: no answer of the core is waited for. A part's shapes
// of a face other than the first are kept in the drawing for as long as a turn that counts brings that face up, and found when one first
// does; this is the one place that says which. Held against the core's own (`modelUnreached`'s `from`) by `edgeShapesCore.test.ts`.
// Free of the window and of the core.

import type { Face, Project, Step } from "../core/types";
import { isSuppressed } from "../state/model";
import { isTurn } from "../state/turn";
import { FIRST_LIE, lieAfter, upOf } from "./lie";
import { faceOfShape } from "./shapeFaces";

/**
 * The faces the list brings up, the face first up not among them, each once, in the order they come up: the face up after each turn
 * that counts (one that is not suppressed), the material lying as the turns above it left it. None for a list with no turn, and for
 * turns that come to no change.
 */
export function facesBroughtUp(steps: readonly Step[]): Face[] {
  const out: Face[] = [];
  let lie = FIRST_LIE;
  for (const step of steps) {
    if (!isTurn(step.task) || isSuppressed(step, steps as Step[])) continue;
    lie = lieAfter(lie, step.task);
    const up = upOf(lie);
    if (up !== "top" && !out.includes(up)) out.push(up);
  }
  return out;
}

/** The faces other than the first whose shapes a step of the project holds, each once: they stay while the step holds them, whether or not a turn brings the face up. */
export function facesHeld(project: Pick<Project, "design" | "steps">): Face[] {
  const held = new Set(project.steps.flatMap((step) => step.regionIds));
  const out: Face[] = [];
  for (const region of project.design?.regions ?? []) {
    if (!region.feature || !held.has(region.id)) continue;
    const face = faceOfShape(region.feature);
    if (face !== null && face !== "top" && !out.includes(face)) out.push(face);
  }
  return out;
}

/** The faces other than the first a part's shapes are wanted of, to write them anew: those a turn brings up and those a step holds shapes of. */
export function facesAsked(project: Pick<Project, "design" | "steps">): Face[] {
  return [...new Set([...facesBroughtUp(project.steps), ...facesHeld(project)])];
}
