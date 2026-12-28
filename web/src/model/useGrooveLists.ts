// The grooves of parts for the screen: asked for when a part is wanted, and again when what a list hangs on changes.

import { useEffect, useSyncExternalStore } from "react";
import type { PlacedModel, Project } from "../core/types";
import type { GrooveAnswer } from "./grooves";
import { grooveKey } from "./grooves";
import { grooveLists } from "./live";

export function useGrooveLists(project: Project, models: readonly PlacedModel[]): { of: (model: PlacedModel) => GrooveAnswer | undefined; looks: number } {
  const looks = useSyncExternalStore(grooveLists.hear, grooveLists.looks);
  const wanted = project.base.held === "axis" ? models : [];
  const keys = wanted.map((model) => grooveKey(project, model)).join("|");
  useEffect(() => {
    for (const model of wanted) void grooveLists.ask(project, model);
    // `keys` stands for the project and the models; `looks` for what was forgotten.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [keys, looks]);
  return { of: (model) => grooveLists.get(project, model), looks };
}
