// The faces of one placed part as they are picked for a lathe profile (`barFaces`): from the part as read and the core's mesh of it,
// and why there are none.

import { useMemo } from "react";
import type { PlacedModel, Project } from "../core/types";
import { barFaces, type BarFace } from "./latheFaces";
import { facesOfMesh } from "./pickFace";
import { partName } from "./scaledPart";
import { useParts, useShownParts } from "./useOutlines";

export interface BarFacesOfPart {
  /** Null while the part is read, and where it has no faces. */
  faces: BarFace[] | null;
  /** Why it has none, in a short line, or null. */
  why: string | null;
}

export const NO_FACES_STL = "A part from an STL file has no faces to pick.";
export const NO_FACES_READ = "This part's faces could not be read, so none can be picked.";

export function useBarFaces(project: Project, model: PlacedModel | undefined): BarFacesOfPart {
  const list = useMemo(() => (model ? [model] : []), [model]);
  const read = useParts(list);
  const { parts } = useShownParts(list);
  const part = model && read.get(partName(model));
  const mesh = model && parts.find((one) => one.id === model.id);
  const design = project.design;
  const deep = design ? design.height * design.scale : 0;
  const thick = project.base.thickness;
  return useMemo(() => {
    if (!model || !part) return { faces: null, why: null };
    if (!part.faces) return { faces: null, why: /\.stl$/i.test(model.name) || !part.facesSetAside ? NO_FACES_STL : NO_FACES_READ };
    if (!mesh) return { faces: null, why: null };
    let of: ReturnType<typeof facesOfMesh>;
    try {
      of = facesOfMesh(part, model.body);
    } catch {
      return { faces: null, why: null };
    }
    const faces = barFaces({ faces: of.faces!, file: of.file, mesh: mesh.triangles, at: mesh.at, axis: [deep / 2, thick / 2] });
    return { faces, why: null };
  }, [model, part, mesh, deep, thick]);
}
