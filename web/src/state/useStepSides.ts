// Which side of the material each step of a project is cut from, as the core says it, kept up with the steps.

import { useEffect, useMemo, useSyncExternalStore } from "react";
import { core } from "../core/client";
import type { Project, StepSide } from "../core/types";
import { useApp } from "./store";
import { sidesCache } from "./sidesCache";
import { sidesAskedKey, sidesQuestion } from "./sidesAsked";
import type { SideShown } from "./turn";

/**
 * The sides of a project's steps, in the order of the list. Empty for a list with no turn, where every step is on side 1 and the
 * core is not asked. Asked once for a list however many ask, and asked anew only when the steps' order, a turn or a suppression
 * changes (at a slant, the bar's size too); the answer for the project's earlier list stays until the new one comes, so that headings do not blink as a step is
 * dragged, and the answer of another project is never shown. When the core fails, no sides.
 */
export function useSidesOf(project: Project): SideShown[] {
  const key = sidesAskedKey(project);
  const scope = project.id;
  useEffect(() => {
    // Without the drawing, which a large project has much of, but at a slant (`sidesQuestion`).
    sidesCache.ask(scope, key, () => core.call("stepSides", sidesQuestion(project)));
    // The project as a whole changes with every edit; only what the sides read is watched.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scope, key]);
  const sides: StepSide[] = useSyncExternalStore(sidesCache.subscribe, () => sidesCache.peek(scope, key));
  // On the 4th axis the headings word a side by the bar's shape as it is now.
  const bar = project.base.held === "axis" ? (project.base.bar ?? "rectangular") : undefined;
  return useMemo(() => (bar ? sides.map((side) => ({ ...side, bar })) : sides), [sides, bar]);
}

/** The sides of the open project's steps. */
export function useStepSides(): SideShown[] {
  const { project } = useApp();
  return useSidesOf(project);
}
