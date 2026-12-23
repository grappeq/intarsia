// Under the list of operations of a bar on the 4th axis: how many sides the one file holds, and its name. It is what the list was
// last worked out to (the Stock and Export tabs work it out), kept through an edit that changes neither (`axisLineKept`).

import { axisLineKept } from "../state/axisLineKept";
import { useApp } from "../state/store";

export function AxisFileLine() {
  const { project, timeline } = useApp();
  const line = axisLineKept(timeline, project);
  return line ? (
    <p className="hint" title={line.stale ? "As last worked out: the project has changed since." : undefined}>
      {line.text}
    </p>
  ) : null;
}
