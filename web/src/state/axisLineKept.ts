// When the line under the list of operations of a bar on the 4th axis ("One file for both sides: ...") stands. The name of the file is
// the core's, given with the stock step by step as the Stock and Export tabs work it out, and the page makes no name of its own. So the
// line is that of the last list worked out, kept while what its words hang on is as it was: the project and its name, that the bar is on
// the axis, and the steps in their order with the turns and what is suppressed (they say which sides are cut from and which steps a
// file holds). A change of a step's settings keeps it, and it is then told as of the last working out. Free of the window and the core.

import type { Project, StockTimeline } from "../core/types";
import { axisFileLine } from "./axisList";
import { sidesKey } from "./turn";

/** What the line's words hang on. `named`: a file is called after one of its steps, so a step renamed changes it. */
function hangsOn(project: Project, named: boolean): string {
  return JSON.stringify([project.id, project.name, project.base.held ?? "bed", sidesKey(project.steps), named ? project.steps.map((s) => s.name) : null]);
}

export interface AxisLine {
  text: string;
  /** The project has changed since the list was worked out. */
  stale: boolean;
}

export function axisLineKept(timeline: { project: Project; result: StockTimeline | null } | null, project: Project): AxisLine | null {
  if (project.base.held !== "axis" || !timeline?.result) return null;
  const text = axisFileLine(timeline.result);
  if (!text) return null;
  if (timeline.project === project) return { text, stale: false };
  const named = timeline.result.files.length > 1 || timeline.result.files.some((f) => f.stepIds.length === 1);
  return hangsOn(timeline.project, named) === hangsOn(project, named) ? { text, stale: true } : null;
}
