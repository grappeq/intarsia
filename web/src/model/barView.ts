// What the panel of a thread on the bar draws and says of its step, worked out from the lists of the part and the core's facts.

import type { BarThreadFacts, BarThreadStep, DrawnThread, Project, Tool } from "../core/types";
import type { TurnedOutline } from "../core/turnedOutline";
import { teethOf, type Teeth } from "./barTeeth";

/** The radius of the outline at a place along the part, mm; 0 past its ends. */
export function radiusAt(points: TurnedOutline["points"], place: number): number {
  let radius = 0;
  for (let i = 1; i < points.length; i++) {
    const [a, ra] = points[i - 1];
    const [b, rb] = points[i];
    if (place >= a && place <= b && b > a) radius = Math.max(radius, ra + ((place - a) / (b - a)) * (rb - ra));
  }
  return radius;
}

/** How far a list scrolled to `at`, `high` high, is to be scrolled for a row from `top`, `row` high, to be seen. */
export const scrolledTo = (at: number, high: number, top: number, row: number): number => (top < at ? top : top + row > at + high ? top + row - high : at);

/** The cutter as the picture of the teeth takes it. */
export const veeOf = (tool: Tool | undefined) => (tool && tool.kind === "v_bit" ? { angle: tool.tipAngle ?? 90, tip: tool.tipDiameter ?? 0, diameter: tool.diameter } : null);

/** The teeth of a thread drawn on the part: its numbers are the list's own. */
export function drawnTeeth(thread: DrawnThread, outline: Pick<TurnedOutline, "points">, tool: Tool | undefined, down?: [number, number] | null): Teeth | null {
  return teethOf({
    crest: thread.crest / 2,
    root: thread.root / 2,
    peg: thread.crest / 2,
    pitch: thread.pitch,
    from: thread.from,
    to: thread.to,
    beyond: { from: radiusAt(outline.points, thread.from - 0.05), to: radiusAt(outline.points, thread.to + 0.05) },
    vee: veeOf(tool),
    down,
  });
}

/**
 * The teeth of a thread by its numbers, from one answer and the step it was asked about, so that nothing in the picture is of another
 * question than the rest: none until the peg and the root are known.
 */
export function typedTeeth(facts: BarThreadFacts, task: Pick<BarThreadStep, "diameter">, outline: Pick<TurnedOutline, "points">, tool: Tool | undefined): Teeth | null {
  const { numbers, peg } = facts;
  if (!numbers || !peg) return null;
  return teethOf({
    crest: Math.max(task.diameter, numbers.root) / 2,
    root: numbers.root / 2,
    peg: peg.across / 2,
    pitch: numbers.pitch,
    from: peg.from,
    to: peg.to,
    beyond: { from: radiusAt(outline.points, peg.from - 0.05), to: radiusAt(outline.points, peg.to + 0.05) },
    vee: veeOf(tool),
    down: facts.v?.down,
  });
}

/** The step of `stepId` as a question had it, where it is still a thread on the bar. */
export function askedStep(project: Project, stepId: string): BarThreadStep | null {
  const task = project.steps.find((step) => step.id === stepId)?.task;
  return task?.type === "bar_thread" ? task : null;
}
