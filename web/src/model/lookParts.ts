// The parts in a stock view of a bar at a slant. The page's arithmetic of lies has no slant, so a part is turned by the core's numbers
// alone: its rotation of the first lie into the angle, and the width and height of the page of that angle. A bar turns about the axis,
// which runs along X through the middle of its section, as it first lay and on the page of any angle: X stays, Y counts from the bar's
// edge as seen and heights from the lowest the bar reaches. Free of the window and of the core.

import type { StepSide } from "../core/types";
import { partsAtStep } from "./lyingAt";
import type { Size } from "./lying";
import type { Shown } from "./shown";
import { isSlantRotation, sizeSaid } from "./slant";

/**
 * The parts with the bar turned by `rotation`: `first` is the material's width, depth and thickness as it first lay, `depth` and `height`
 * those of the page of the angle. Each part's place is worked into its triangles.
 */
export function partsAtAngle(parts: readonly Shown[], rotation: readonly (readonly number[])[], first: Size, depth: number, height: number): Shown[] {
  const [, a, b] = rotation[1];
  const [, c, d] = rotation[2];
  return parts.map((part) => {
    const out = new Float32Array(part.triangles.length);
    for (let i = 0; i + 2 < out.length; i += 3) {
      const y = part.triangles[i + 1] + part.at[1] - first[1] / 2;
      const z = part.triangles[i + 2] + part.at[2] - first[2] / 2;
      out[i] = part.triangles[i] + part.at[0];
      out[i + 1] = depth / 2 + a * y + b * z;
      out[i + 2] = height / 2 + c * y + d * z;
    }
    return { id: part.id, triangles: out, at: [0, 0, 0] };
  });
}

/**
 * The parts beside the stock at a step of the list: at a slant turned by the rotation and the size the core says of the step, none where
 * it says no size; else as `partsAtStep` lays them. `side`: the step's own, as the timeline has it.
 */
export function partsInStock(parts: readonly Shown[], side: StepSide | null | undefined, sides: readonly StepSide[], stepId: string | null | undefined, first: Size): Shown[] {
  if (side && isSlantRotation(side.rotation)) {
    const size = sizeSaid(side.size);
    return size ? partsAtAngle(parts, side.rotation, first, size[1], size[2]) : [];
  }
  return partsAtStep(parts, sides, stepId, first);
}
