// The sides among the chips of "Stock, step by step" and in its status line, for a list with a turn over of the material. The
// core says which side each step is cut from (`TimelineStep.side`); this only words it, for the project as it was worked out.

import type { BarShape, Step, StepSide, TimelineStep } from "../core/types";
import { axisLieWords } from "../state/axisList";
import { lieWords, sideHeadings } from "../state/turn";

/** Whether a turn counts in the list that was worked out: only then are the sides named. */
export function hasSides(steps: TimelineStep[]): boolean {
  return steps.some((s) => (s.side?.stretch ?? 0) > 0);
}

/**
 * The small label to put before each chip: "Side 1" before the first step of a side, null for the others. All null for a list
 * with no turn that counts, or where a step of the timeline is not among the project's steps.
 */
export function chipLabels(made: Step[], steps: TimelineStep[]): (string | null)[] {
  const none = steps.map(() => null);
  if (!hasSides(steps)) return none;
  const ordered: Step[] = [];
  const sides: StepSide[] = [];
  for (const s of steps) {
    const step = made.find((j) => j.id === s.stepId);
    if (!step || !s.side) return none;
    ordered.push(step);
    sides.push(s.side);
  }
  return sideHeadings(ordered, sides, "").map((h) => h?.name ?? null);
}

/**
 * What the status line says of the side, after its usual words: "Side 2, turned over about Y." Null for a list with no turn. `bar`:
 * of a bar on the 4th axis, its shape: the side is then said as the list's headings say it, "Side 2, back face up."
 */
export function sideSentence(steps: TimelineStep[], step: TimelineStep, bar?: BarShape): string | null {
  if (!hasSides(steps) || !step.side) return null;
  if (bar && step.side.angle !== undefined) return `Side ${step.side.side}, ${axisLieWords(step.side.side, step.side.angle, bar)}.`;
  const lie = lieWords(step.side.lie);
  return lie === "as laid down" ? `Side ${step.side.side}.` : `Side ${step.side.side}, ${lie}.`;
}
