// A turn on the 4th axis (`{ type: "turn", to }`), as it is told from a turn by hand, and what follows from its angle alone. Free of
// the window and of the core; it needs nothing of the model, so that the turns' own files can use it.

import type { Step, Task, TurnStep } from "../core/types";

import { coreAngle } from "../model/slant";

export { lieOfAngle } from "../model/lie";

/** The quarter angles, which the turn's panel offers as chips. A turn may be to any angle. */
export const QUARTER_ANGLES = [0, 90, 180, 270] as const;

/** True for a turn on the 4th axis. */
export function isAxisTurn(task: Task | Pick<TurnStep, "to">): task is TurnStep & { to: number } {
  return (task as Partial<TurnStep> | undefined)?.to !== undefined;
}

/** "On the axis, to 90°": the list's line for a turn on the axis. */
export const axisTurnWords = (to: number): string => `On the axis, to ${coreAngle(to)}°`;

/** The angle the bar is at once the first `index` steps of the list are done: the last turn on the axis that is not suppressed, else 0. */
export function barAngle(steps: readonly Step[], index: number = steps.length): number {
  let angle = 0;
  for (const step of steps.slice(0, Math.max(0, index))) if (step.task?.type === "turn" && step.task.to !== undefined && !step.suppressed) angle = step.task.to;
  return coreAngle(angle);
}

/** The next of 0, 90, 180 and 270 above `angle`: from 30 to 90, from 300 to 0. */
export const nextQuarter = (angle: number): number => ((Math.floor(coreAngle(angle) / 90) + 1) * 90) % 360;
