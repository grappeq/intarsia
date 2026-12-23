// How the material of the open project is held, as the core says it, and the way a component makes a change of it.

import { useCallback, useEffect, useSyncExternalStore } from "react";
import { core } from "../core/client";
import type { MaterialHeld, Project } from "../core/types";
import type { AxisResult } from "./axis";
import { heldAsked, heldCache, heldKey } from "./heldCache";
import { useApp, useDispatch } from "./store";

/**
 * `materialHeld` of a project: undefined before the core has first answered, or where it failed. While a change is being asked, the
 * answer for the project before it stays; whether it is on the axis is read from `project.base.held`, which is never behind.
 */
export function useMaterialHeldOf(project: Project): MaterialHeld | undefined {
  const key = heldKey(project);
  const scope = project.id;
  useEffect(() => {
    heldCache.ask(scope, key, () => core.call("materialHeld", heldAsked(project)));
    // Only what `materialHeld` reads is watched.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scope, key]);
  return useSyncExternalStore(heldCache.subscribe, () => heldCache.peek(scope, key));
}

/** `materialHeld` of the open project. */
export function useMaterialHeld(): MaterialHeld | undefined {
  const { project } = useApp();
  return useMaterialHeldOf(project);
}

/**
 * Makes a change of `state/axis` on the open project: `edit((p) => setTailstock(p, true))`. Null where it was made, else why not, to
 * be shown.
 */
export function useAxisEdit(): (change: (project: Project) => AxisResult) => string | null {
  const { project } = useApp();
  const dispatch = useDispatch();
  return useCallback(
    (change) => {
      const tried = change(project);
      if ("refused" in tried) return tried.refused;
      if (tried.project !== project)
        dispatch({
          type: "updateProject",
          update: (p) => {
            const made = change(p);
            return "project" in made ? made.project : p;
          },
        });
      return null;
    },
    [project, dispatch],
  );
}
