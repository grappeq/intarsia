// A part's underside shapes hang on the stock's thickness: their heights are mm above the bottom with that face up, so a stock made
// thicker or thinner by some mm raises or lowers them by as much (held against the core's own build by `undersidesCore.test.ts`, for a
// part lifted and for a stock thicker than the part). The page carries them in the same change that changes the thickness, so that a
// kept height is never of another thickness than the stock's, and a build never reads a stale one. Free of the window and the core.

import type { Design, Feature, FlatArea, Project } from "../core/types";
import { isUnderside } from "./shapeFaces";

/** A shape's feature with every height raised by `by` mm: floor, top, a point hole's tip and the levels an outline keeps. */
export function featureRaised(feature: Feature, by: number): Feature {
  const out: Feature = { ...feature, floor: feature.floor + by };
  if (feature.top !== undefined) out.top = feature.top + by;
  if (feature.hole?.tip !== undefined) out.hole = { ...feature.hole, tip: feature.hole.tip + by };
  if (feature.areas) out.areas = feature.areas.map((area): FlatArea => ({ ...area, floor: area.floor + by, ...(area.top !== undefined ? { top: area.top + by } : {}) }));
  return out;
}

/** The drawing with the heights of every underside shape raised by `by` mm. The same drawing where there is none or `by` is 0. */
export function undersideRaised(design: Design, by: number): Design {
  if (by === 0 || !design.regions.some((region) => isUnderside(region.feature))) return design;
  return { ...design, regions: design.regions.map((region) => (isUnderside(region.feature) ? { ...region, feature: featureRaised(region.feature!, by) } : region)) };
}

/**
 * The project `next`, a change of `before`, with the underside shapes raised by the change of the stock's thickness, for every part
 * that has them whether or not a turn counts, since a step may hold them. The same project where the thickness is the same or the
 * project is another.
 */
export function withThicknessCarried(before: Project, next: Project): Project {
  const by = next.base.thickness - before.base.thickness;
  if (next === before || by === 0 || next.id !== before.id || !next.design) return next;
  const design = undersideRaised(next.design, by);
  return design === next.design ? next : { ...next, design };
}
