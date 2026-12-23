// How the material lies before a turn step and after it, from the core's lie of the step. For a turn that counts the core's lie is
// where it ends; for one that is suppressed it is where the material lies unturned, the lie before the step, and the turn's own
// change is put on that to say where the turn would take it. Free of the window and of the core.

import type { StepSide, TurnStep } from "../core/types";
import { after, changeOfTask, inverse, type Rot } from "../model/lie";
import { lieOf } from "../model/lying";

/**
 * The lie before a turn step and the lie it would end in, from the core's rotation for the step: `after` is where the turn takes the
 * material, `before` where it lies above the step. A suppressed turn leaves the material as it lies, but says where it would take it.
 * Null where the core has not given a lie.
 */
export function turnLies(task: Pick<TurnStep, "about" | "angle" | "moves" | "to">, side: Partial<Pick<StepSide, "rotation">> | undefined, suppressed = false): { before: Rot; after: Rot } | null {
  // A turn on the 4th axis says where it ends, not what it changes: the lie before it cannot be told from it.
  if (task.to !== undefined) return null;
  const given = lieOf(side?.rotation);
  if (!given) return null;
  const change = changeOfTask(task);
  return suppressed ? { before: given, after: after(given, change) } : { before: after(given, inverse(change)), after: given };
}
