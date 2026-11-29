// The parts as the 3D look shows them. Free of the window, so that it can be
// tested.

/** A part to be shown: its triangles as it stands, nine numbers each, with the part at the stock's corner on its bottom, and where it lies. */
export interface Shown {
  triangles: Float32Array;
  /** Where the corner of its box lies, and how far it is lifted off the stock's bottom, mm. */
  at: [number, number, number];
}

type P3 = [number, number, number];

/**
 * The box round the stock and every part shown, in the stock's millimetres with z up from the stock's bottom: its lowest and its
 * highest corner. A part that reaches out of the stock makes it larger, so that all of the part is in view.
 */
export function partsBox(stock: readonly [number, number, number], parts: readonly Shown[]): [P3, P3] {
  const low: P3 = [0, 0, 0];
  const high: P3 = [stock[0], stock[1], stock[2]];
  for (const { triangles, at } of parts) {
    for (let i = 0; i + 2 < triangles.length; i += 3) {
      for (let axis = 0; axis < 3; axis++) {
        const value = triangles[i + axis] + at[axis];
        if (value < low[axis]) low[axis] = value;
        if (value > high[axis]) high[axis] = value;
      }
    }
  }
  return [low, high];
}

/**
 * How far from the middle of a box the camera stands to have all of the box in view, whichever way it is looked at: the box is
 * `spans` along x, y and z, the camera sees `fov` degrees from top to bottom, and the view is `aspect` times as wide as high.
 */
export function viewDistance(spans: readonly [number, number, number], fov: number, aspect: number): number {
  const radius = Math.hypot(...spans) / 2;
  const vertical = ((fov * Math.PI) / 180) / 2;
  const horizontal = Math.atan(Math.tan(vertical) * (aspect > 0 ? aspect : 1));
  // The ball round the box, inside the narrower of the two angles, with a little air.
  return (radius / Math.sin(Math.min(vertical, horizontal))) * 1.1;
}

/** What is said under the 3D look of the parts that are not in it, or nothing. Short: why is beside each part in the panel. */
export function shownNote(total: number, shown: number, reading: number): string {
  const lacking = total - shown - reading;
  if (lacking > 0) return lacking === total ? (total === 1 ? "The part cannot be shown." : "No part can be shown.") : `${lacking} of ${total} parts cannot be shown.`;
  return reading > 0 && shown === 0 ? "Reading…" : "";
}
