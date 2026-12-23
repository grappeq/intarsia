// The line the core refuses a step on the axis with while a value is missing, shown by the field where the value is typed. The words
// are the core's alone (`stepCuts`, of the probe in `axisProbe`).

import { useEffect, useState } from "react";
import { core } from "../core/client";
import type { Project } from "../core/types";
import { lineProbe, type MissingValue } from "./axisProbe";

export type { MissingValue };

/** The core's line for a value that is missing on the axis; null where none is missing, or the core says nothing. */
export function useMissingLine(project: Project, missing: MissingValue): string | null {
  const probe = lineProbe(project, missing);
  const key = probe && JSON.stringify([project.id, probe.project.base, probe.project.machine, probe.project.design?.width, probe.project.design?.height]);
  const [said, setSaid] = useState<{ key: string; line: string | null } | null>(null);
  useEffect(() => {
    if (!probe || key === null) return;
    let gone = false;
    core.call("stepCuts", probe.project, probe.stepId).then(
      (answer) => !gone && setSaid({ key, line: answer && "refused" in answer ? (answer.refused[0] ?? null) : null }),
      () => {},
    );
    return () => {
      gone = true;
    };
    // The probe is made anew at every render; what it holds is in the key.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return key !== null && said?.key === key ? said.line : null;
}
