// How the material lies at each step of the list as it is now. The core says it (`stepSides`), but its answer comes a moment after a
// change: until then the page holds the answer for the list as it was, or none. Read as it is, a step added after a turn, or one below a
// turn just made or changed, would lie as the material first did, and a depth could be held to the wrong thickness. The lies are the
// page's own arithmetic of the turns (`lieCore.test.ts` holds it against the core's), so they are worked out here where the answer
// does not fit the list. Its words (the lie, the turn, the moves) stay the core's. Free of the window and of the core.

import type { Step, StepSide } from "../core/types";
import { isTurn } from "../state/turn";
import { lieAfterStep } from "../state/turnPanel";
import { FIRST_LIE, sameLie, upOf, type Rot } from "./lie";
import { isFirstLie, lieOf } from "./lying";
import { coreAngle, isSlantAngle, slantRotation } from "./slant";

// The same lists give the same answer, so that what watches it is not run anew at every draw.
const made = new WeakMap<readonly Step[], { sides: readonly StepSide[]; out: StepSide[] }>();

/**
 * The sides of the steps: `sides` itself where it names the list's steps, no more and no fewer, each with the lie, the side number and
 * the stretch the turns of the list give it (and for a list with no turn, where it says no side but the first), else a side per step
 * with its lie, face and number from the turns. A turn counts as the core counts it, one of no change too, and its own side is that
 * after it.
 */
export function sidesNow(sides: readonly StepSide[], steps: readonly Step[] | undefined): StepSide[] {
  if (!steps || (!steps.some((step) => step.task && isTurn(step.task)) && sides.every((one) => one.side === 1))) return sides as StepSide[];
  const before = made.get(steps);
  if (before && before.sides === sides) return before.out;
  const known = new Map(sides.map((side) => [side.stepId, side]));
  let lie: Rot = FIRST_LIE;
  let turns = 0;
  // The angle of a bar on the 4th axis: a slant is none of the lies, and is told by its angle.
  let angle = 0;
  // A step taken out, the last one too, leaves its side in the answer: the count of the steps tells.
  let fits = sides.length === steps.length;
  const worked = steps.map((step): StepSide => {
    if (step.task && isTurn(step.task) && !step.suppressed) {
      lie = lieAfterStep(lie, step as Step & { task: typeof step.task });
      // A turn on the 4th axis to where the bar lies already starts no side; a turn by hand always counts.
      const to = step.task.to === undefined ? undefined : coreAngle(step.task.to);
      if (to === undefined || to !== angle) turns++;
      angle = to ?? angle;
    }
    const said = known.get(step.id);
    if (isSlantAngle(angle)) {
      const at = { side: turns + 1, sideName: `side ${turns + 1}`, stretch: turns };
      const same = said?.face === null && Math.abs((said.angle ?? NaN) - angle) < 1e-6;
      fits &&= same && said!.side === at.side && said!.stretch === at.stretch;
      return same ? { ...said!, ...at } : { stepId: step.id, ...at, face: null, lie: null, rotation: slantRotation(angle), angle };
    }
    const saidLie = said ? (lieOf(said.rotation) ?? FIRST_LIE) : null;
    const same = saidLie !== null && sameLie(saidLie, lie);
    const side = { side: turns + 1, sideName: `side ${turns + 1}`, stretch: turns };
    fits &&= same && said!.side === side.side && said!.stretch === side.stretch;
    if (said && same) return { ...said, ...side };
    return { stepId: step.id, ...side, face: upOf(lie), lie: null, rotation: (isFirstLie(lie) ? FIRST_LIE : lie) as number[][] };
  });
  const out = fits ? (sides as StepSide[]) : worked;
  made.set(steps, { sides, out });
  return out;
}
