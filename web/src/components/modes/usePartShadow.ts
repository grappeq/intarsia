// A part drawn in the flat drawing as it will stand, while a mode turns it or makes it another size: the shadow of its triangles,
// in place of its outline and its shapes.

import type { Design } from "../../core/types";
import { shadowPath } from "../../model/rotateSums";
import type { Quat, V3 } from "../../model/turnRings";
import { useShownParts } from "../../model/useOutlines";
import type { Meanwhile } from "./mode";
import "./modes.css";

/** `on` while the mode is on; `held` is the part and what is done to it about `pivot`, or null. */
export function usePartShadow(design: Design, on: boolean, held: { part: number; pivot: V3; turn?: Quat; scale?: number } | null): Pick<Meanwhile, "hides" | "stands"> {
  // A part's triangles are megabytes: asked for in the mode alone, where they are ready by the time a handle is dragged.
  const { parts } = useShownParts(design.models, on);
  const part = held && parts.find((one) => one.id === held.part);
  const path = part ? shadowPath(part.triangles, part.at, held.turn ?? [0, 0, 0, 1], held.pivot, design.height * design.scale, held.scale) : null;
  const hides = (id: number | undefined) => path !== null && id !== undefined && id === held!.part;
  return { hides, stands: (id) => (path && hides(id) ? { d: path, className: "part-shadow" } : null) };
}
