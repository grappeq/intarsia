// The keys of the levels of a part kept before version 10, written as soon as
// the part's file is at hand, so that its levels can be picked without anyone
// asking for it. Only keys are written: no shape moves, and nothing is undone.

import { useEffect, useSyncExternalStore } from "react";
import { useApp, useDispatch } from "../state/store";
import { createLevelKeying } from "./levels";
import { featuresOf, outlines, partOf } from "./live";

const keying = createLevelKeying(async (model) => featuresOf(await partOf(model.fingerprint), model));

/**
 * Writes the keys of the open project's parts' levels that lack them, whenever its drawing has such a part: again when a file that
 * could not be had is brought, and when the drawing changes, as on opening a project or an undo.
 */
export function useLevelKeys(): void {
  const { project } = useApp();
  const dispatch = useDispatch();
  const design = project.design;
  // A model whose file was missing and has been brought is looked for again, as its outline is.
  const looked = useSyncExternalStore(outlines.hear, outlines.looks);
  useEffect(() => {
    keying(design, (update) => dispatch({ type: "updateProject", update }));
  }, [design, dispatch, looked]);
}
