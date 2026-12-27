// What is asked of the core for the clearances of a bar on the 4th axis, which the 3D views draw over it, and at what angle.
// Free of the window.

import type { ClearancesAsk, Project, Step, Tool } from "../core/types";
import { slantRotation } from "../model/slant";
import { barAngle } from "./axisTurn";
import { stepToolIds } from "./model";
import { lastStepOpen, noteStepOpen, reachAsk } from "./reachBit";

/**
 * A 3D view shows `step` as open. Noted only where it is another than the one last noted: a view made anew for the same step must not
 * take back a bit picked by hand.
 */
export function noteStepShown(projectId: string, step: Step): void {
  if (lastStepOpen(projectId) !== step.id) noteStepOpen(projectId, step.id, stepToolIds(step));
}

/** Whether `lie` (nine numbers row by row, empty for the first lie) is the bar turned to `angle`, a slant too. */
const liesAt = (lie: string, angle: number): boolean => {
  const at = lie === "" ? slantRotation(0).flat() : lie.split(",").map(Number);
  return at.length === 9 && slantRotation(angle).flat().every((v, i) => Math.abs(v - at[i]) < 1e-3);
};

/** The angle the bar lies at in a view that draws it as `lie` (`lieShownKey`): one the list turns it to. Null where none is. */
export function angleShown(project: Project, lie: string): number | null {
  const angles = [0, ...project.steps.map((_, i) => barAngle(project.steps, i + 1))];
  return angles.find((angle) => liesAt(lie, angle)) ?? null;
}

/**
 * The question for the bit shown (`tool`, null: none) of the step at `at` (-1: of no step), in a view that draws the bar as `lie`.
 * `upShown` false: the view's side that is up is not one the answer's depth can be of.
 */
export function clearancesAsk(project: Project, tool: Tool | null | undefined, at: number, lie: string): { ask: ClearancesAsk; upShown: boolean } {
  const shown = angleShown(project, lie);
  const angle = shown ?? (at >= 0 ? barAngle(project.steps, at) : 0);
  if (!tool) return { ask: { angle }, upShown: shown !== null };
  const { spots: _spots, holesOf: _holes, ...ask } = reachAsk(project, tool, at, { angle });
  return { ask, upShown: shown !== null };
}

/**
 * A text that changes when the answer may. The core reads more here than for a reach: the finishing allowance, which steps part off
 * with the bit, the steps a bar refuses. So it is all of the project but the drawing's shapes and parts, of which only the outlines of
 * parts say something: which has an area open to the waste, where a pocket runs out round the part.
 */
export function clearancesKey(project: Project, ask: ClearancesAsk): string {
  const { design, ...rest } = project;
  return JSON.stringify([rest, design ? [design.width, design.height, design.scale, design.regions.filter((r) => r.feature?.kind === "outline").map((r) => [r.id, !!r.feature!.areas?.some((area) => area.open)])] : null, ask]);
}
