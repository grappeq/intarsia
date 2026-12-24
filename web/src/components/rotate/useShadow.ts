// What the flat drawing shows of what is being turned in the Rotate mode: a part alone, turned by any of its angles, as the shadow
// of its triangles; a selection turned about Z, its shapes and parts turned as they are.

import type { Design } from "../../core/types";
import { shadowPath } from "../../model/rotateSums";
import { useShownParts } from "../../model/useOutlines";
import { previewHolds } from "../../state/rotateTurns";
import type { Meanwhile } from "../modes/mode";
import type { Rotate } from "./useRotate";

export function useShadow(design: Design, rotate: Rotate): Meanwhile {
  const height = design.height * design.scale;
  // A part's triangles are megabytes: asked for in the mode alone, where they are ready by the time a handle is dragged.
  const { parts } = useShownParts(design.models, rotate.on);
  const { preview } = rotate;
  const part = preview && preview.part !== null ? parts.find((one) => one.id === preview.part) : undefined;
  const path = preview && part ? shadowPath(part.triangles, part.at, preview.turn, preview.pivot, height) : null;
  const hides = (id: number | undefined) => path !== null && id !== undefined && id === preview!.part;
  return {
    hides,
    stands: (id) => (path && hides(id) ? { d: path, className: "rotate-shadow" } : null),
    transform(shape, of) {
      if (!preview || preview.part !== null || !previewHolds(preview, design, of, shape)) return undefined;
      const [, , z, w] = preview.turn;
      const [x, y] = preview.pivot;
      // Anticlockwise on the stock is against the picture's turn, whose Y runs down.
      return `rotate(${(-2 * Math.atan2(z, w) * 180) / Math.PI} ${x} ${height - y})`;
    },
  };
}
