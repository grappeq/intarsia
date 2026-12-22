// What the page shows and picks shapes for now (`pickView`), as a hook: drawn again when the sides, the open step or the switch change.

import { pickView, type PickView } from "../model/pickingFace";
import { sidesNow } from "../model/sidesNow";
import { usePickSide } from "./pickSide";
import { useApp } from "./store";
import { useSidesOf } from "./useStepSides";

/**
 * The view of the open project. While the drawing is edited, the first side's. `withTurn` is for the 3D view alone: with a turn open it
 * is the material as that turn leaves it; everything else is of the switch's side.
 */
export function usePickView(withTurn: boolean): PickView {
  const { project, activeStepId, arranging } = useApp();
  const sides = useSidesOf(project);
  const choice = usePickSide(project.id);
  return pickView(arranging ? [] : sidesNow(sides, project.steps), project.steps, arranging ? null : activeStepId, choice, withTurn);
}
