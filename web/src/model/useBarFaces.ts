// The faces of one placed part as they are picked for a lathe profile (`barFacesOfPart`), from the part as read and the core's mesh of it.

import { useMemo } from "react";
import type { PlacedModel, Project } from "../core/types";
import { barFacesOfPart, type BarFacesOfPart } from "./latheFaces";
import { partName } from "./scaledPart";
import { useParts, useShownParts } from "./useOutlines";

export function useBarFaces(project: Project, model: PlacedModel | undefined): BarFacesOfPart {
  const list = useMemo(() => (model ? [model] : []), [model]);
  const read = useParts(list);
  const { parts } = useShownParts(list);
  const part = model && read.get(partName(model));
  const mesh = model && parts.find((one) => one.id === model.id);
  const design = project.design;
  const thick = project.base.thickness;
  return useMemo(() => {
    if (!model || !part) return { faces: null, why: null };
    return barFacesOfPart(project, model, part, mesh);
    // Of the project only the stock's depth and thickness are used, which place the bar's axis.
  }, [model, part, mesh, design?.height, design?.scale, thick]);
}
