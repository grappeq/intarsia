// The stock as one face of the material, or the bar turned to an angle, sees it at a point of the list, from the worker that holds the
// timeline last made: asked for when a view is chosen to look from, and again when the project, the point or the view changes. The answer
// of an earlier question is never shown for a later one.

import { useEffect, useState } from "react";
import { core } from "../core/client";
import type { Project } from "../core/types";
import { askLook, type Look, type Seen } from "../model/lookViews";

/** What has been asked for and what came of it: null for no view to be had there. */
type Answer = { project: Project; at: number; look: Look; seen: Seen | null };

/**
 * The view of `look` at point `at` of the list worked out for `project`, or `undefined` while it is asked for or when none is chosen,
 * and null where none is to be had (the timeline held is another's: work the stock out first).
 */
export function useSeenFrom(project: Project, at: number, look: Look | null): Seen | null | undefined {
  const [answer, setAnswer] = useState<Answer | null>(null);
  useEffect(() => {
    if (look === null) return;
    let current = true;
    void askLook((name, ...args) => core.call(name, ...args) as never, project, at, look).then((seen) => current && setAnswer({ project, at, look, seen }));
    return () => {
      current = false;
    };
  }, [project, at, look]);
  if (look === null || !answer || answer.project !== project || answer.at !== at || answer.look !== look) return undefined;
  return answer.seen;
}
