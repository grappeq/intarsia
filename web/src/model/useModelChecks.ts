// What the core says of how the parts sit in the stock, kept up with the project.

import { useEffect, useMemo, useState } from "react";
import { core } from "../core/client";
import type { ModelCheck, Project } from "../core/types";

/** What the core says of each placed part, by the part's number. Empty while it is being asked, and when it cannot say; the same map while nothing changes. */
export function useModelChecks(project: Project): Map<number, ModelCheck[]> {
  const [checks, setChecks] = useState<ModelCheck[]>([]);
  const design = project.design;
  // What the checks depend on: the parts, the page and the stock's thickness.
  const [models, width, height, scale, thickness] = [design?.models, design?.width, design?.height, design?.scale, project.base.thickness];
  useEffect(() => {
    // No parts: nothing is asked of the core, and nothing drawn again.
    if (!models?.length) return setChecks((now) => (now.length === 0 ? now : []));
    let here = true;
    // Without the shapes and the steps, which the checks do not read and a large project has many of.
    const asked: Project = { ...project, steps: [], design: design ? { ...design, regions: [], layers: undefined } : null };
    core.call("modelChecks", asked).then(
      (said) => here && setChecks(said),
      () => here && setChecks([]),
    );
    return () => {
      here = false;
    };
    // The project as a whole changes with every edit; only what the checks read is watched.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [models, width, height, scale, thickness]);
  // The same map for as long as the checks are the same, so that what is worked out from it is not worked out again.
  return useMemo(() => {
    const by = new Map<number, ModelCheck[]>();
    for (const check of checks) by.set(check.model, [...(by.get(check.model) ?? []), check]);
    return by;
  }, [checks]);
}
