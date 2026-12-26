// What an agent is told of a part seen round the bar, besides what was cut into it: what is left on it, and the steps that turned the
// bar as they cut whose cuts were not held against it. Nothing was looked for in such a cut, so it is never said to have taken nothing.
// Free of the window and of the core.

import type { LeftRound, PartChecked, Project, StockTimeline } from "../core/types";

const r3 = (n: number) => Math.round(n * 1000) / 1000;

export const UNCHECKED_ROUND_MEANING =
  " notCheckedRound: these steps cut while the bar turned and were not held against the part, whose lines round the bar were not at hand. Nothing was looked for, so none of their cuts being found says nothing of them.";
export const LEFT_ROUND_MEANING =
  " leftRound: what stands on the part at the end of the list, seen round the bar, over the part's own length (no neck or stem past its ends); alongTheBar is mm from the bar's low end, degreesRound as the bar's angle counts. overOutline is further out than the part reaches anywhere round it there, which turning leaves; forOtherSteps is under that, on a flat or in a hole, which no turning takes: no fault. Material left is no error by itself. What is seen from above on level faces is not said again (leftOnLevelFaces is then null) where every place of it is at one of these and no deeper than that accounts for. leftOnSlopedFaces is null where its deepest is accounted for so: the two here give the most that stands anywhere on the part.";

export const TURNED_SHAPES_SAY =
  "Left out of shapes and of the count of shapes not cut: slopes in a stretch a lathe profile turned, and an outline held where the parted part hangs. leftRound and the parting off say what is left there.";

const namesOf = (ids: readonly string[], project: Pick<Project, "steps">) => ids.map((id) => `"${project.steps.find((s) => s.id === id)?.name ?? id}"`);

const uncheckedSays = (names: string[]) => `what ${names.join(", ")} cut while the bar turned is not checked against the part`;

/** A line of the steps whose cuts while the bar turned were not checked against the part, at the end of the list; null where all were. */
export function uncheckedRoundLine(part: Pick<PartChecked, "notCheckedRoundSteps">, project: Pick<Project, "steps">): string | null {
  const ids = part.notCheckedRoundSteps ?? [];
  return ids.length > 0 ? uncheckedSays(namesOf(ids, project)) : null;
}

/** The same of part `model` among the first `at` entries of the list, those of side `side` alone where one is named. */
export function uncheckedRoundBy(result: StockTimeline, project: Pick<Project, "steps">, model: number, at: number, side?: number): string | null {
  const ids = result.steps
    .slice(0, at)
    .filter((step) => (side === undefined || step.side?.side === side) && step.against?.some((a) => a.model === model && a.notCheckedRound))
    .map((step) => step.stepId);
  return ids.length > 0 ? uncheckedSays(namesOf(ids, project)) : null;
}

const where = (left: LeftRound) => `up to ${r3(left.most)} mm, thickest ${r3(left.along)} mm along the bar and ${r3(left.round)} degrees round it`;

/** What is left on the part seen round, in lines. */
export function leftRoundLines(part: Pick<PartChecked, "leftRound">): string[] {
  const { overOutline, forOtherSteps } = part.leftRound ?? {};
  return [
    ...(overOutline ? [`material left seen round over the part's outline, which turning leaves, ${where(overOutline)}`] : []),
    ...(forOtherSteps ? [`material left seen round on a flat or in a hole, for other steps and no fault, ${where(forOtherSteps)}`] : []),
  ];
}

const leftAs = (left: LeftRound) => ({ most: r3(left.most), alongTheBar: r3(left.along), degreesRound: r3(left.round), area: r3(left.area), volume: r3(left.volume) });

/** The two as fields of a part's answer; nothing where there is neither. */
export function roundFields(part: Pick<PartChecked, "leftRound" | "notCheckedRoundSteps">, project: Pick<Project, "steps">) {
  const { overOutline, forOtherSteps } = part.leftRound ?? {};
  const ids = part.notCheckedRoundSteps ?? [];
  return {
    ...(overOutline || forOtherSteps ? { leftRound: { ...(overOutline ? { overOutline: leftAs(overOutline) } : {}), ...(forOtherSteps ? { forOtherSteps: leftAs(forOtherSteps) } : {}) } } : {}),
    ...(ids.length > 0 ? { notCheckedRound: { stepIds: ids, steps: ids.map((id) => project.steps.find((s) => s.id === id)?.name ?? id), says: uncheckedRoundLine(part, project)! } } : {}),
  };
}
