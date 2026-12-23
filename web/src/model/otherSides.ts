// What the other side brings up of a part, in words. Once a turn over brings the underside up, what the first side said as "N mm²
// not reached" or "N holes not reached" is a plain fact of where the part is cut from: "From side 2: a recess and 2 holes". The
// shapes only that side sees are those of its face that the other face has no counterpart of: the same kind, in the same place.
// Free of the window and of the core.

import type { Design, DesignRegion, FlatArea, StepSide } from "../core/types";
import { isPlainEdge } from "./features";
import { levelsOf } from "./levels";
import { faceOfShape, keyWithoutFace, sidesWithFace, type KeyFace } from "./shapeFaces";
import { sidesWords } from "./undersideWaits";

/** How many of each kind of shape, in the words the page uses for kinds of shape. */
export interface KindCounts {
  recess: number;
  hole: number;
  edge: number;
  slope: number;
}

/** The kind of shape a region is, for counting: null for what is no thing the other side brings up (the part's outline, a face at the surface, a plain edge). */
export function countedKind(region: Pick<DesignRegion, "feature">): keyof KindCounts | null {
  const feature = region.feature;
  if (!feature || feature.lost || isPlainEdge(feature)) return null;
  if (feature.kind === "surface") return "slope";
  if (feature.kind === "edge") return "edge";
  if (feature.kind === "hole" || feature.hole) return "hole";
  // A flat area lower than what is round it; one at the part's surface is its face, and the outline is the part.
  if (feature.kind === "area" && feature.top !== undefined) return "recess";
  return null;
}

/** The tolerance of "the same place", mm: outlines found from either face are the same rings within the last digits of a float. */
const SAME = 0.01;

const boxOf = (region: DesignRegion): [number, number, number, number] => {
  const xs = region.outer.map((p) => p[0]);
  const ys = region.outer.map((p) => p[1]);
  return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
};

/**
 * Whether two shapes are the same thing seen from either face: a hole right through, in the same place. A recess, a blind hole or a
 * slope of one face is never the other's, even where both lie over the same ground: they are cut from different sides.
 */
function counterpart(a: DesignRegion, b: DesignRegion): boolean {
  if (countedKind(a) !== "hole" || countedKind(b) !== "hole") return false;
  if (a.feature?.hole?.end !== "through" || b.feature?.hole?.end !== "through") return false;
  if ((a.feature?.hole?.end ?? null) !== (b.feature?.hole?.end ?? null)) return false;
  const [p, q] = [boxOf(a), boxOf(b)];
  return p.every((value, i) => Math.abs(value - q[i]) <= SAME);
}

/**
 * The part's shapes of `face` that its other face has no counterpart of: what only a side with that face up sees. Shapes written
 * beside it of the other face are those of the drawing (`design`); none where the part has none of that face.
 */
export function seenOnly(design: Pick<Design, "regions">, modelId: number, face: "top" | "bottom"): DesignRegion[] {
  const mine = design.regions.filter((region) => region.feature?.model === modelId);
  const other = face === "top" ? "bottom" : "top";
  const [here, there] = [mine.filter((r) => faceOfShape(r.feature) === face), mine.filter((r) => faceOfShape(r.feature) === other)];
  return here.filter((region) => countedKind(region) !== null && !there.some((other) => counterpart(region, other)));
}

/**
 * The recesses of a face that the core gives as levels of its outline, not as shapes of their own: each outline of the face with the
 * areas (keyed) lower than its highest floor, which is the face itself, and that no shape of the part has the key of (a hole or a
 * recess shape that the outline's areas also list). The same rule as the page's levels: `levelsOf` of the outline, the face apart.
 */
export function recessLevels(design: Pick<Design, "regions">, modelId: number, face: "top" | "bottom"): { outline: DesignRegion; areas: FlatArea[] }[] {
  const mine = design.regions.filter((region) => region.feature?.model === modelId);
  const keys = new Set(mine.filter((region) => region.feature!.kind !== "outline" && faceOfShape(region.feature) !== null).map((region) => keyWithoutFace(region.feature!.key)));
  const out: { outline: DesignRegion; areas: FlatArea[] }[] = [];
  for (const outline of mine) {
    const feature = outline.feature!;
    if (feature.kind !== "outline" || feature.lost || faceOfShape(feature) !== face) continue;
    const levels = levelsOf(outline);
    if (levels.length === 0) continue;
    const surface = levels[0].floor;
    const areas = levels.filter((area) => area.floor < surface - 1e-6 && !keys.has(keyWithoutFace(area.key!)));
    if (areas.length > 0) out.push({ outline, areas });
  }
  return out;
}

/** The counts by kind of the shapes only a side with `face` up sees (`seenOnly`, and the recesses that are levels of the outline). */
export function seenOnlyFrom(design: Pick<Design, "regions">, modelId: number, face: "top" | "bottom"): KindCounts {
  const counts: KindCounts = { recess: 0, hole: 0, edge: 0, slope: 0 };
  for (const region of seenOnly(design, modelId, face)) counts[countedKind(region)!]++;
  for (const { areas } of recessLevels(design, modelId, face)) counts.recess += areas.length;
  return counts;
}

const WORDS: [keyof KindCounts, string, string][] = [
  ["recess", "recess", "recesses"],
  ["hole", "hole", "holes"],
  ["edge", "edge", "edges"],
  ["slope", "slope", "slopes"],
];

/** "a recess and 2 holes", "a recess, 2 holes and a slope": the kinds in this order, one as "a". Empty for none. */
export function countsWords(counts: KindCounts): string {
  const parts = WORDS.filter(([kind]) => counts[kind] > 0).map(([kind, one, many]) => (counts[kind] === 1 ? `a ${one}` : `${counts[kind]} ${many}`));
  if (parts.length <= 1) return parts[0] ?? "";
  return `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}`;
}

/** One line of what another side brings up. */
export interface FromSide {
  /** The numbers of the sides that have the face up. */
  sides: number[];
  face: KeyFace;
  counts: KindCounts;
  /** "From side 2: a recess and 2 holes". */
  text: string;
}

/**
 * What the sides that have the face first underneath up bring up of a part that the first side does not: a line, or none for a list
 * where no side has it up, or a part whose underside shows nothing more. For the sides that have the face first up, what only they
 * see (the face first up's own, after a second turn over) is said the same way, when the underside is the first side's.
 */
export function fromOtherSides(design: Pick<Design, "regions">, modelId: number, sides: readonly StepSide[]): FromSide | null {
  const where = sidesWithFace(sides, "bottom");
  if (where.length === 0) return null;
  const counts = seenOnlyFrom(design, modelId, "bottom");
  const said = countsWords(counts);
  return said === "" ? null : { sides: where, face: "bottom", counts, text: `From ${sidesWords(where)}: ${said}` };
}
