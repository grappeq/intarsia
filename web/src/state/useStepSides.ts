// Which side of the material each step of a project is cut from, as the core says it, kept up with the steps.

import { useEffect, useSyncExternalStore } from "react";
import { core } from "../core/client";
import type { Project, StepSide } from "../core/types";
import { useApp } from "./store";
import { sidesCache } from "./sidesCache";
import { sidesKey } from "./turn";

/**
 * The sides of a project's steps, in the order of the list. Empty for a list with no turn, where every step is on side 1 and the
 * core is not asked. Asked once for a list however many ask, and asked anew only when the steps' order, a turn or a suppression
 * changes; the answer for the project's earlier list stays until the new one comes, so that headings do not blink as a step is
 * dragged, and the answer of another project is never shown. When the core fails, no sides.
 */
export function useSidesOf(project: Project): StepSide[] {
  const key = sidesKey(project.steps);
  const scope = project.id;
  useEffect(() => {
    // Without the drawing, which the sides do not read and a large project has much of.
    sidesCache.ask(scope, key, () => core.call("stepSides", { ...project, design: null }));
    // The project as a whole changes with every edit; only what the sides read is watched.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scope, key]);
  return useSyncExternalStore(sidesCache.subscribe, () => sidesCache.peek(scope, key));
}

/** The sides of the open project's steps. */
export function useStepSides(): StepSide[] {
  const { project } = useApp();
  return useSidesOf(project);
}
