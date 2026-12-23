// Under the list of operations of a bar on the 4th axis: how many sides the one file holds, and its name. It is what the list was
// last worked out to (the Stock and Export tabs work it out); nothing is said while that is of an earlier project.

import { axisFileLine } from "../state/axisList";
import { useApp } from "../state/store";

export function AxisFileLine() {
  const { project, timeline } = useApp();
  if (project.base.held !== "axis" || !timeline?.result || timeline.project !== project) return null;
  const line = axisFileLine(timeline.result);
  return line ? <p className="hint">{line}</p> : null;
}
