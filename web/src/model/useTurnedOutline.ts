// The outline of a turned part for its panel, asked of the core and asked again when the part, its place or the bar changes.

import { useEffect, useState } from "react";
import { core } from "../core/client";
import type { TurnedOutline } from "../core/turnedOutline";
import type { PlacedModel, Project } from "../core/types";
import { bodyRange } from "./bodies";
import { withGiven } from "./given";
import { partOf } from "./live";
import { partName } from "./scaledPart";

async function ask(model: PlacedModel, project: Project): Promise<TurnedOutline | null> {
  const part = await partOf(model);
  return withGiven((withPart) =>
    core.call("turnedOutline", partName(model), model, bodyRange(part, model.body), project, withPart ? { triangles: part.triangles, ...(part.faces ? { faces: part.faces } : {}) } : undefined),
  );
}

/** What the outline hangs on: not the list of steps, so that typing in a field asks nothing. The bar's length is the drawing's, scaled. */
export const outlineKey = (project: Project, model: PlacedModel): string =>
  JSON.stringify([model, project.base, project.machine, project.design?.width, project.design?.height, project.design?.scale]);

/**
 * The outline of `model` on the bar of `project`, or null while it is not known and where it cannot be had: no part, a file of it
 * that is missing, a core without the call. Why a part cannot be read is said on the part's own row.
 */
export function useTurnedOutline(project: Project, model: PlacedModel | undefined): TurnedOutline | null {
  const key = model ? outlineKey(project, model) : "";
  const [known, setKnown] = useState<{ key: string; model: number; outline: TurnedOutline | null } | null>(null);
  useEffect(() => {
    if (!model) return;
    let current = true;
    ask(model, project)
      .catch(() => null)
      .then((outline) => current && setKnown({ key, model: model.id, outline }));
    return () => {
      current = false;
    };
    // `key` stands for the project and the model.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  // While the same part is asked about anew, what was drawn stays.
  return known && known.model === model?.id ? known.outline : null;
}
