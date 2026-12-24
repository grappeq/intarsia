// What the flat drawing shows of what is being moved: the drawn shapes selected, and the parts with their shapes, carried along.

import type { MovePreview } from "../../state/moveMode";
import type { Meanwhile } from "../modes/mode";

export function moveMeanwhile(preview: MovePreview | null): Meanwhile {
  return {
    hides: () => false,
    stands: () => null,
    transform(shape, of) {
      if (!preview || !((of !== undefined && preview.parts.includes(of)) || preview.shapes.includes(shape))) return undefined;
      const [dx, dy] = preview.by;
      // The picture's Y runs down.
      return `translate(${dx} ${0 - dy})`;
    },
  };
}
