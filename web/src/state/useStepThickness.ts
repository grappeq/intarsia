// The stock's thickness as the material lies where a step is cut, as a hook: what a step's depth fields are held to.

import type { Step } from "../core/types";
import { useApp } from "./store";
import { stepWhereBy, type StepWhere } from "./stepWhere";
import { useStepSides } from "./useStepSides";

/** With an edge up it is the stock's depth along that edge, not the first lie's thickness. */
export function useStepThickness(step: Step): number {
  return useStepWhere(step).thickness;
}

/** Where a step is cut as the material lies there: the thickness and how it lies. */
export function useStepWhere(step: Step): StepWhere {
  const { project } = useApp();
  const sides = useStepSides();
  return stepWhereBy(sides, step.id, project);
}
