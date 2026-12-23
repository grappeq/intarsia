// The rapid moves of a file's problems, grouped by what they lie over. The letters of a part's levels are the core's: they are asked
// for once, for a step tied to a part with a rapid move in its file, and the groups are named when the answer is there.

import { useEffect, useMemo, useState } from "react";
import { core } from "../core/client";
import type { Project, ShapeCut, SimProblem, StepSide } from "../core/types";
import { hasRapid } from "../model/rapid";
import { rapidMoves, type RapidMoves } from "../model/rapidMoves";
import { isTied } from "../model/tie";
import { sidesQuestion } from "../state/sidesAsked";
import { sidesKey } from "../state/turn";

/** The sides the groups' words go by: asked with the drawing at a slant, where the size of a part's side hangs on it (`sidesQuestion`). */
export const rapidSides = (project: Project): Promise<StepSide[]> =>
  sidesKey(project.steps) === "" ? Promise.resolve([]) : core.call("stepSides", sidesQuestion(project)).catch(() => []);

/**
 * The rapid moves of `problems`, a step's, in `project`: with no group named until the core has said the step's cuts, and for a
 * step that is not tied, never. `project` is as the file was made, so that what is asked is of that.
 */
export function useRapidMoves(problems: readonly SimProblem[], project: Project, stepId: string): RapidMoves {
  const step = project.steps.find((s) => s.id === stepId);
  const ask = hasRapid(problems) && step !== undefined && isTied(step);
  const [known, setKnown] = useState<{ project: unknown; stepId: string; cuts: ShapeCut[] | null; sides: StepSide[] } | null>(null);
  useEffect(() => {
    if (!ask) return;
    let current = true;
    // The sides say how the material lies where the step is cut, which the words of a part that stands low are of.
    Promise.all([core.call("stepCuts", project as Project, stepId), rapidSides(project)])
      .then(([answer, lying]) => current && setKnown({ project, stepId, cuts: answer && "cuts" in answer ? answer.cuts : null, sides: lying }))
      .catch(() => current && setKnown({ project, stepId, cuts: null, sides: [] }));
    return () => {
      current = false;
    };
  }, [ask, project, stepId]);
  const cuts = ask && known?.project === project && known.stepId === stepId ? known.cuts : null;
  const sides = ask && known?.project === project && known.stepId === stepId ? known.sides : undefined;
  return useMemo(() => rapidMoves(problems, project, stepId, cuts, sides), [problems, project, stepId, cuts, sides]);
}
