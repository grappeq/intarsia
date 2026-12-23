// A facing's depth is filled from a part when the step is made. A turn put above it later leaves the number as it was, and the part
// may no longer lie below it. The project keeps no record of when a depth was filled, so this is told by the numbers: the depth is
// the one a part gave with the bar as it lay before a turn above, and not the one it gives as the bar lies now. Free of the window
// and of the core.

import type { Project, Step } from "../core/types";
import { barAngle, lieOfAngle } from "../state/axisTurn";
import { facingDepthToPart } from "./facingDepth";
import { thicknessLying } from "./lyingAt";
import { isSlantAngle } from "./slant";

export const DEPTH_BEFORE_TURN = "This depth is from the part as it lay before a turn above.";

/**
 * True where the facing `step` of a bar on the 4th axis has the depth a part gave before one of the turns above it, and would not be
 * given that depth now. `usual` is the depth of a new facing no part says anything of: it tells nothing.
 */
export function facingDepthBeforeTurn(project: Pick<Project, "steps" | "design" | "base">, step: Step, usual: number): boolean {
  const task = step.task;
  if (project.base.held !== "axis" || task.type !== "facing" || task.depth === usual) return false;
  const index = project.steps.findIndex((one) => one.id === step.id);
  if (index < 0) return false;
  // What a part gives with the bar at `angle`; null at a slant.
  const given = (angle: number) => {
    if (isSlantAngle(angle)) return null;
    const lie = lieOfAngle(angle);
    return facingDepthToPart(step, project.design, thicknessLying(lie, project.design, project.base.thickness), lie);
  };
  if (given(barAngle(project.steps, index)) === task.depth) return false;
  return project.steps
    .slice(0, index)
    .some((one, i) => one.task?.type === "turn" && one.task.to !== undefined && !one.suppressed && given(barAngle(project.steps, i)) === task.depth);
}
