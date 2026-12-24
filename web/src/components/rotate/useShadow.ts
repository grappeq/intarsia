// What the flat drawing shows of what is being turned in the Rotate mode: a part alone, turned by any of its angles, as the shadow
// of its triangles; a selection turned about Z, its shapes and parts turned as they are.

import type { Design } from "../../core/types";
import { previewHolds } from "../../state/rotateTurns";
import type { Meanwhile } from "../modes/mode";
import { usePartShadow } from "../modes/usePartShadow";
import type { Rotate } from "./useRotate";

export function useShadow(design: Design, rotate: Rotate): Meanwhile {
  const height = design.height * design.scale;
  const { preview } = rotate;
  const shadow = usePartShadow(design, rotate.on, preview && preview.part !== null ? { part: preview.part, pivot: preview.pivot, turn: preview.turn } : null);
  return {
    ...shadow,
    transform(shape, of) {
      if (!preview || preview.part !== null || !previewHolds(preview, design, of, shape)) return undefined;
      const [, , z, w] = preview.turn;
      const [x, y] = preview.pivot;
      // Anticlockwise on the stock is against the picture's turn, whose Y runs down.
      return `rotate(${(-2 * Math.atan2(z, w) * 180) / Math.PI} ${x} ${height - y})`;
    },
  };
}
