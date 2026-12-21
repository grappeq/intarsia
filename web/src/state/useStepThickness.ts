// The stock's thickness as the material lies where a step is cut, as a hook: what a step's depth fields are held to.

import type { Step } from "../core/types";
import { thicknessAtStep } from "../model/lyingAt";
import { useApp } from "./store";
import { stepWhereBy, type StepWhere } from "./stepWhere";
import { useStepSides } from "./useStepSides";

/** With an edge up it is the stock's depth along that edge, not the first lie's thickness. */
export function useStepThickness(step: Step): number {
  const { project } = useApp();
  const sides = useStepSides();
  return thicknessAtStep(sides, step.id, project.design, project.base.thickness);
}

/** Where a step is cut as the material lies there: the thickness and how it lies. */
export function useStepWhere(step: Step): StepWhere {
  const { project } = useApp();
  const sides = useStepSides();
  return stepWhereBy(sides, step.id, project);
}
