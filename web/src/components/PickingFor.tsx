// The small switch over the drawing's view while no step is open and a turn brings a part's underside up: which side shapes are
// picked for. The view shows that side, shapes are picked for it, and a new step goes to it. The choice is the page's, not the project's.

import { switchSides } from "../model/pickingFace";
import { sideLabel } from "../model/between";
import { pickSide, usePickSide } from "../state/pickSide";
import { useApp, useDispatch } from "../state/store";
import { useStepSides } from "../state/useStepSides";
import { isByHand } from "../state/model";

export function PickingFor() {
  const { project, activeStepId, arranging } = useApp();
  const dispatch = useDispatch();
  const sides = useStepSides();
  const chosen = usePickSide(project.id);
  const active = project.steps.find((step) => step.id === activeStepId);
  const offered = switchSides(sides);
  // Over a part's view only: with no part there is nothing of another face to pick.
  if (arranging || offered.length === 0 || (project.design?.models ?? []).length === 0 || (active && !isByHand(active.task))) return null;
  const on = chosen !== null && offered.includes(chosen) ? chosen : 1;
  const pick = (side: number) => {
    if (side === on) return;
    pickSide.set(project.id, side);
    // What was picked is of the face that is no longer up.
    dispatch({ type: "setSelection", ids: [] });
  };
  return (
    <div className="picking-for" role="group" aria-label="Picking for">
      <span className="picking-for-label">Picking for</span>
      <span className="seg picking-for-segments">
        {offered.map((side) => (
          <button key={side} type="button" aria-pressed={side === on} onClick={() => pick(side)}>
            {sideLabel(side)}
          </button>
        ))}
      </span>
    </div>
  );
}
