// The stock as one face of the material sees it at a point of the list, from the worker that holds the timeline last made: asked for
// when a face is chosen to look from, and again when the project, the point or the face changes. The answer of an earlier question is
// never shown for a later one.

import { useEffect, useState } from "react";
import { core } from "../core/client";
import type { Face, Project, SeenFrom } from "../core/types";

/** What `seenFrom` gives. */
export interface Seen {
  seen: SeenFrom;
  heights: Float32Array;
}

/** What has been asked for and what came of it: null for no view kept of that face there. */
type Answer = { project: Project; at: number; face: Face; seen: Seen | null };

/**
 * The view of `face` at point `at` of the list worked out for `project`, or `undefined` while it is asked for or when no face is chosen,
 * and null where the worker keeps none (the timeline held is another's: work the stock out first).
 */
export function useSeenFrom(project: Project, at: number, face: Face | null): Seen | null | undefined {
  const [answer, setAnswer] = useState<Answer | null>(null);
  useEffect(() => {
    if (face === null) return;
    let current = true;
    core
      .call("seenFrom", project, at, face)
      .then((seen) => current && setAnswer({ project, at, face, seen }))
      .catch(() => current && setAnswer({ project, at, face, seen: null }));
    return () => {
      current = false;
    };
  }, [project, at, face]);
  if (face === null || !answer || answer.project !== project || answer.at !== at || answer.face !== face) return undefined;
  return answer.seen;
}
