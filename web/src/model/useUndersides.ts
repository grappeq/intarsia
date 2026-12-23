// A part's shapes of the face first underneath, kept up with the list: found and written as soon as a turn over comes to count in
// a list with parts, and again when the stock's thickness changes. Quietly, with no step to undo (`createUndersideKeeper`).

import { useEffect } from "react";
import { useApp, useDispatch } from "../state/store";
import { angleKeeper, undersideKeeper } from "./live";

/** Keeps the open project's parts' undersides, whenever the project changes. */
export function useUndersides(): void {
  const { project } = useApp();
  const dispatch = useDispatch();
  useEffect(() => {
    undersideKeeper(project, (update) => dispatch({ type: "updateProject", update }));
    angleKeeper(project, (update) => dispatch({ type: "updateProject", update }));
  }, [project, dispatch]);
}
