// A turn on the 4th axis (`{ type: "turn", to }`), as it is told from a turn by hand, and what follows from its angle alone. Free of
// the window and of the core; it needs nothing of the model, so that the turns' own files can use it.

import type { Step, Task, TurnStep } from "../core/types";
import { FIRST_LIE, moved, type Rot } from "../model/lie";

/** The angles a bar is turned to: quarter turns only, for now. */
export const QUARTER_ANGLES = [0, 90, 180, 270] as const;

/** True for a turn on the 4th axis. */
export function isAxisTurn(task: Task | Pick<TurnStep, "to">): task is TurnStep & { to: number } {
  return (task as Partial<TurnStep> | undefined)?.to !== undefined;
}

/** "On the axis, to 90°": the list's line for a turn on the axis. */
export const axisTurnWords = (to: number): string => `On the axis, to ${to}°`;

/** How a bar turned to a quarter angle lies against how it first lay: a turn about X. */
export function lieOfAngle(to: number): Rot {
  return to === 90 || to === 180 || to === 270 ? moved(FIRST_LIE, { about: "x", angle: to }) : FIRST_LIE;
}

/** The angle the bar is at once the first `index` steps of the list are done: the last turn on the axis that is not suppressed, else 0. */
export function barAngle(steps: readonly Step[], index: number = steps.length): number {
  let angle = 0;
  for (const step of steps.slice(0, Math.max(0, index))) if (step.task?.type === "turn" && step.task.to !== undefined && !step.suppressed) angle = step.task.to;
  return angle;
}
