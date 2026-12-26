// Where a step's own preview is of the list and not of the step by itself: a bar on the 4th axis that a step of the list turns in
// its cuts. The core then takes the whole list through for it (`fromList` in the preview). Free of the window.

import type { Project } from "../core/types";
import { isSuppressed } from "../state/model";
import { isTurningType } from "./turningNew";

/** Whether the preview of this step's pocket is of the list. A suppressed step counts as in the list for its own preview. */
export function shownFromList(project: Pick<Project, "base" | "steps">, stepId: string): boolean {
  return project.base.held === "axis" && project.steps.some((s) => isTurningType(s.task.type) && (s.id === stepId || !isSuppressed(s, project.steps)));
}
