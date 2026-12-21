// A shape's heights, raised: what a part's shapes of the face underneath and of an edge hang on. Free of the window and the core.

import type { Feature, FlatArea } from "../core/types";

/** A shape's feature with every height raised by `by` mm: floor, top, a point hole's tip and the levels an outline keeps. */
export function featureRaised(feature: Feature, by: number): Feature {
  const out: Feature = { ...feature, floor: feature.floor + by };
  if (feature.top !== undefined) out.top = feature.top + by;
  if (feature.hole?.tip !== undefined) out.hole = { ...feature.hole, tip: feature.hole.tip + by };
  if (feature.areas) out.areas = feature.areas.map((area): FlatArea => ({ ...area, floor: area.floor + by, ...(area.top !== undefined ? { top: area.top + by } : {}) }));
  return out;
}
