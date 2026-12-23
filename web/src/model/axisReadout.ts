// What the 3D view says of the place under the pointer. On the bed: X, Y and Z from the drawn stock's corner and top. On the 4th axis:
// in the frame of the file, X from the zero by the headstock (`axisOriginX`), Y and Z from the axis, which runs through the middle of
// the stock as it is drawn. Free of the window, so that it can be tested.

import type { Project } from "../core/types";
import { axisOriginX } from "./axisView";

/** A place in the view's own frame: from the stock's corner in x and y, z 0 on its top face. */
export interface Place {
  x: number;
  y: number;
  z: number;
}

/** A number to `digits` places, never "-0". */
const said = (v: number, digits: number): string => (Math.abs(v) < 0.5 / 10 ** digits ? 0 : v).toFixed(digits);

/** The words for `hit`, on a stock drawn `depth` deep and `thickness` high. Where the zero along the bar is not known, X is not given. */
export function placeWords(project: Project, hit: Place, depth: number, thickness: number): string {
  const x0 = axisOriginX(project);
  if (x0 === undefined) return `X ${hit.x.toFixed(1)}   Y ${hit.y.toFixed(1)}   Z ${hit.z === 0 ? "0, surface" : hit.z.toFixed(2)}`;
  const across = `Y ${said(hit.y - depth / 2, 1)}   Z ${said(hit.z + thickness / 2, 2)}`;
  return x0 === null ? `X not known   ${across}   (from the axis)` : `X ${said(hit.x - x0, 1)}   ${across}   (zero: headstock, axis)`;
}
