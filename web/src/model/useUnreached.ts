// What no side of the list reaches of a part, for the screen: asked for when a part is shown, and again when what it hangs on changes.

import { useEffect, useSyncExternalStore } from "react";
import type { PlacedModel, Project, StockTimeline, Unreached } from "../core/types";
import { unreachedNotes } from "./live";
import { asTurned } from "./turnedParts";
import { turnCounts } from "./undersides";

/**
 * What no side reaches of a part, as of the project now: an `Unreached`, null where there is nothing to say (no turn that counts in
 * the list, the part not placed, no triangles), undefined while it is not known and where it could not be had. Nothing is asked of
 * the core for a list with no turn that counts. `timeline` is the stock as last worked out: of it are the lathe profiles that cut.
 */
export function useUnreached(whole: Project, model: PlacedModel | undefined, timeline: { project: Project; result: Pick<StockTimeline, "steps"> | null } | null): Unreached | null | undefined {
  const project = asTurned(timeline, whole);
  useSyncExternalStore(unreachedNotes.hear, unreachedNotes.looks);
  const asking = model !== undefined && turnCounts(project.steps) && project.design !== null;
  useEffect(() => {
    if (asking) void unreachedNotes.ask(project, model);
    // The project as a whole changes with every edit; what the answer hangs on is in `unreachedKey`, which `ask` looks at.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [asking, project.design?.models, whole.steps, timeline, project.base.thickness, project.design?.width, project.design?.height]);
  if (!model || !turnCounts(project.steps)) return model ? null : undefined;
  return unreachedNotes.get(project, model);
}
