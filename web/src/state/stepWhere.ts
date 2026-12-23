// Where a step is cut, as the material lies there: the stock's thickness and how it lies. The first lie's thickness is not
// the step's once the material stands on an edge or lies spun. Free of the window.

import type { Project, Step, StepSide } from "../core/types";
import { lieAtStep, thicknessAtStep } from "../model/lyingAt";
import type { Rot } from "../model/lie";
import { isSlantRotation, saidOfStep } from "../model/slant";
import { sidesNow } from "../model/sidesNow";
import { sidesOf } from "../model/undersideWaits";

export interface StepWhere {
  /** The stock's thickness as the material lies at the step, mm. */
  thickness: number;
  /** How the material lies there; null for the first lie. At a slant the slant's rotation, which is none of the lies (`atSlant`). */
  lie: Rot | null;
  /** False at a slant where the core has not said the size yet: `thickness` is then not the step's, and no depth is said from it. */
  sized?: false;
}

/**
 * Where the step `stepId` is cut, from the sides of the list, and from its turns where the sides are behind it or not in (`sidesNow`).
 * A step that neither names lies as the material first did.
 */
export const stepWhereBy = (sides: readonly StepSide[], stepId: string | null | undefined, project: Pick<Project, "design" | "base"> & { steps?: readonly Step[] }): StepWhere => {
  const now = sidesNow(sides, project.steps);
  const side = stepId ? now.find((one) => one.stepId === stepId) : undefined;
  const rotation = side?.rotation;
  // At a slant there is no lie, and null would read as the first one.
  const lie = isSlantRotation(rotation) ? (rotation as unknown as Rot) : lieAtStep(now, stepId);
  const thickness = thicknessAtStep(now, stepId, project.design, project.base.thickness);
  // At a slant the size is the core's alone.
  if (isSlantRotation(rotation)) {
    const size = saidOfStep(side).size;
    return size ? { thickness: size[2], lie } : { thickness, lie, sized: false };
  }
  return { thickness, lie };
};

/** True where the step is cut with the bar at a slant. */
export const atSlant = (where: Pick<StepWhere, "lie">): boolean => isSlantRotation(where.lie);

/** Where a step is cut, by the sides the page has now, for where no hook can be called. */
export const stepWhereNow = (project: Pick<Project, "id" | "steps" | "design" | "base">, stepId: string | null | undefined): StepWhere => stepWhereBy(sidesOf(project), stepId, project);

/**
 * Where a step is cut that is about to be put into the list: as the step before it lies, which is the one named by `after`, else
 * the one at `index - 1`, else the last of the list. The first lie at the head of the list and where the sides do not name it.
 */
export function stepWhereNew(
  sides: readonly StepSide[],
  steps: readonly { id: string }[],
  where: { index?: number; after?: string },
  project: Pick<Project, "design" | "base"> & { steps?: readonly Step[] },
): StepWhere {
  const before = where.after ?? (where.index === undefined ? steps[steps.length - 1]?.id : steps[where.index - 1]?.id);
  return stepWhereBy(sides, before, project);
}
