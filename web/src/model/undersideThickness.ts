// A part's shapes of the other faces hang on the stock's size. Those of the underside: their heights are mm above the bottom with that
// face up, so a stock made thicker or thinner by some mm raises or lowers them by as much (held against the core's own build by
// `undersidesCore.test.ts`, for a part lifted and for a stock thicker than the part). Those of an edge lie on the edge's page, where the
// stock's width, depth and thickness make up the page and its heights: a stock made larger moves the shapes that lie from its far side
// (`pageShift`, held against the core by `edgeShapesCore.test.ts`). The page carries them in the same change that changes the size, so
// that a kept height is never of another size than the stock's, and a build never reads a stale one. Free of the window and the core.

import type { Design, Project } from "../core/types";
import { edgeShifted, EDGES, pageShift } from "./edgePage";
import { featureRaised } from "./featureHeights";
import { faceOfShape, isUnderside } from "./shapeFaces";

export { featureRaised };

/** The size of the material as it first lies, as the core reads it: the drawing's page as placed, and the thickness. */
export const stockOf = (project: Pick<Project, "design" | "base">): [number, number, number] => [(project.design?.width ?? 0) * (project.design?.scale ?? 1), (project.design?.height ?? 0) * (project.design?.scale ?? 1), project.base.thickness];

/** The drawing with the heights of every underside shape raised by `by` mm. The same drawing where there is none or `by` is 0. */
export function undersideRaised(design: Design, by: number): Design {
  if (by === 0 || !design.regions.some((region) => isUnderside(region.feature))) return design;
  return { ...design, regions: design.regions.map((region) => (isUnderside(region.feature) ? { ...region, feature: featureRaised(region.feature!, by) } : region)) };
}

/**
 * The project `next`, a change of `before`, with the shapes of the other faces carried by the change of the stock's size, for every
 * part that has them whether or not a turn counts, since a step may hold them: the underside's raised by the change of thickness, an
 * edge's moved by what its page shifts. The same project where the size is the same or the project is another.
 */
export function withStockCarried(before: Project, next: Project): Project {
  if (next === before || next.id !== before.id || !next.design || !before.design || !next.design.regions.some((region) => region.feature && faceOfShape(region.feature) !== "top")) return next;
  const [from, to] = [stockOf(before), stockOf(next)];
  const by = to[2] - from[2];
  const shifts = new Map<string, [number, number, number]>(EDGES.map((face) => [face, pageShift(face, from, to)]));
  const moved = (face: string) => shifts.get(face)?.some((n) => n !== 0) === true;
  if (by === 0 && !EDGES.some(moved)) return next;
  let changed = false;
  const regions = next.design.regions.map((region) => {
    if (!region.feature) return region;
    const face = faceOfShape(region.feature);
    const made = face === "bottom" ? (by === 0 ? region : { ...region, feature: featureRaised(region.feature, by) }) : face !== null && moved(face) ? edgeShifted(region, shifts.get(face)!) : region;
    changed ||= made !== region;
    return made;
  });
  return changed ? { ...next, design: { ...next.design, regions } } : next;
}

/** `withStockCarried`, as it was called when only the thickness was carried. */
export const withThicknessCarried = withStockCarried;
