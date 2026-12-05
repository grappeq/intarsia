// Which shapes of the open step the core says have nothing to cut, for the drawing and the 3D view to mark. The same question the
// step's panel asks (`stepCuts`), asked here once for the drawing, so that the panel's own code stays as it is.

import { useEffect, useMemo, useState } from "react";
import { core } from "../core/client";
import type { Step } from "../core/types";
import { nothingShapes, type CutsSaid } from "../model/tiedLook";
import { useApp } from "../state/store";

const NONE: ReadonlySet<number> = new Set();

/** How long the project is to stay as it is before the core is asked, ms: not at every move of a drag, as `useChangedSteps` waits. */
const ASK_AFTER = 333;

/**
 * The shapes of a step tied to the part that have nothing to cut; none for a step that is not tied, while the core has not answered,
 * and for an answer made for another step or for other shapes than the step has now. Asked a third of a second after the project
 * last changed; an answer that comes for an older project than the one asked about last is dropped.
 */
export function useNothingToCut(step: Step | undefined, tied: boolean): ReadonlySet<number> {
  const { project } = useApp();
  const [known, setKnown] = useState<{ id: string; shapes: string; answer: CutsSaid } | null>(null);
  const id = step?.id;
  const shapes = step ? step.regionIds.join(",") : "";
  useEffect(() => {
    if (!tied || id === undefined) {
      setKnown(null);
      return;
    }
    let current = true;
    const timer = setTimeout(() => {
      core
        .call("stepCuts", project, id)
        .then((answer) => current && setKnown({ id, shapes, answer: answer as CutsSaid }))
        .catch(() => current && setKnown({ id, shapes, answer: null }));
    }, ASK_AFTER);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [project, id, tied, shapes]);
  const mine = tied && known && known.id === id && known.shapes === shapes ? known.answer : null;
  return useMemo(() => (mine ? nothingShapes(mine) : NONE), [mine]);
}
