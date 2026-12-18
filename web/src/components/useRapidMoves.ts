// The rapid moves of a file's problems, grouped by what they lie over. The letters of a part's levels are the core's: they are asked
// for once, for a step tied to a part with a rapid move in its file, and the groups are named when the answer is there.

import { useEffect, useMemo, useState } from "react";
import { core } from "../core/client";
import type { Project, ShapeCut, SimProblem } from "../core/types";
import { hasRapid } from "../model/rapid";
import { rapidMoves, type RapidMoves } from "../model/rapidMoves";
import { isTied } from "../model/tie";


/**
 * The rapid moves of `problems`, a step's, in `project`: with no group named until the core has said the step's cuts, and for a
 * step that is not tied, never. `project` is as the file was made, so that what is asked is of that.
 */
export function useRapidMoves(problems: readonly SimProblem[], project: Project, stepId: string): RapidMoves {
  const step = project.steps.find((s) => s.id === stepId);
  const ask = hasRapid(problems) && step !== undefined && isTied(step);
  const [known, setKnown] = useState<{ project: unknown; stepId: string; cuts: ShapeCut[] | null } | null>(null);
  useEffect(() => {
    if (!ask) return;
    let current = true;
    core
      .call("stepCuts", project as Project, stepId)
      .then((answer) => current && setKnown({ project, stepId, cuts: answer && "cuts" in answer ? answer.cuts : null }))
      .catch(() => current && setKnown({ project, stepId, cuts: null }));
    return () => {
      current = false;
    };
  }, [ask, project, stepId]);
  const cuts = ask && known?.project === project && known.stepId === stepId ? known.cuts : null;
  return useMemo(() => rapidMoves(problems, project, stepId, cuts), [problems, project, stepId, cuts]);
}
