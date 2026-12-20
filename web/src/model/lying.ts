// A part as the material lies once it is turned over: the 3D view of a side that is not the first shows the part, its shapes and their
// number tags where that side sees them. The core's rotation of the first lie into a side (`StepSide.rotation`) is, for the turns over
// by hand, a flip of each of the material's axes or none: a point `p` of the first lie lies at `size - p` along a flipped axis, as the
// core's `point_as_lying` has it. Free of the window and of the core, so that it can be tested.

import type { DesignRegion, EdgeAlong, FlatArea, Feature, Ring } from "../core/types";
import { faceOfShape, type KeyFace } from "./shapeFaces";
import type { Shown } from "./shown";
import type { ShapeTag } from "./tiedLook";

/** What each of the material's axes does when it is turned over: 1 where it stays, -1 where it is turned end for end. X, Y and Z. */
export type Flips = [1 | -1, 1 | -1, 1 | -1];

/** The material's size as it first lay: along X, along Y and thick, mm. */
export type Size = readonly [number, number, number];

/**
 * The flips of a lie, from the core's rotation row by row: null where it is not a flip of axes, which no turn by hand makes. The
 * first lie has all three as 1.
 */
export function flipsOf(rotation: readonly (readonly number[])[] | undefined): Flips | null {
  if (!rotation || rotation.length !== 3 || rotation.some((row) => row.length !== 3)) return null;
  for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) if (i !== j && rotation[i][j] !== 0) return null;
  const sign = (n: number): 1 | -1 | null => (n === 1 ? 1 : n === -1 ? -1 : null);
  const [x, y, z] = [sign(rotation[0][0]), sign(rotation[1][1]), sign(rotation[2][2])];
  return x === null || y === null || z === null ? null : [x, y, z];
}

/** True for the first lie: no axis is turned. */
export const isFirstLie = (flips: Flips | null | undefined): boolean => !flips || flips.every((f) => f === 1);

/** A text that says which lie, for what a scene is made of. */
export const flipsKey = (flips: Flips | null | undefined): string => (flips && !isFirstLie(flips) ? flips.join(",") : "");

/** Where a point of the first lie lies once the material lies as `flips`: along a turned axis, from the other end. */
export function pointLying(flips: Flips, size: Size, p: readonly [number, number, number]): [number, number, number] {
  return [flips[0] > 0 ? p[0] : size[0] - p[0], flips[1] > 0 ? p[1] : size[1] - p[1], flips[2] > 0 ? p[2] : size[2] - p[2]];
}

/**
 * The parts as the material lies as `flips`: each one's triangles with the part's place worked in (so that the part is at the origin),
 * turned with the material. The same list where the lie is the first; the winding of a triangle is kept, for a turn over is no mirror.
 */
export function shownLying(parts: readonly Shown[], flips: Flips | null, size: Size): Shown[] {
  if (!flips || isFirstLie(flips)) return [...parts];
  return parts.map((part) => {
    const out = new Float32Array(part.triangles.length);
    for (let i = 0; i + 2 < out.length; i += 3) {
      const [x, y, z] = pointLying(flips, size, [part.triangles[i] + part.at[0], part.triangles[i + 1] + part.at[1], part.triangles[i + 2] + part.at[2]]);
      out[i] = x;
      out[i + 1] = y;
      out[i + 2] = z;
    }
    return { id: part.id, triangles: out, at: [0, 0, 0] };
  });
}

/** A ring seen as the material lies: its points turned, and the ring turned round where an odd number of the plan's axes are turned, so that it winds as it did. */
function ringLying(ring: Ring, flips: Flips, size: Size): Ring {
  const turned = ring.map(([x, y]): [number, number] => [flips[0] > 0 ? x : size[0] - x, flips[1] > 0 ? y : size[1] - y]);
  return reversing(flips) ? turned.reverse() : turned;
}

/** Whether a ring is turned round (an odd number of the plan's axes are turned): its places then count from the other end. */
const reversing = (flips: Flips): boolean => flips[0] * flips[1] < 0;

/**
 * A place on an `n`-point ring as the ring lies turned round: point `k` is point `n - 1 - k` of the reversed ring, so the place
 * `k + f` between points `k` and `k + 1` is `n - 1 - (k + f)`, wrapped into 0 to below `n` (the closing edge included).
 */
function placeReversed(place: number, n: number): number {
  const at = (((n - 1 - place) % n) + n) % n;
  return at >= n ? 0 : at;
}

/** The stretch a bevel runs along, on the ring as it lies: the places reversed with the ring, and the ends swapped, for the stretch still runs forward along the stored points. */
function alongLying(along: EdgeAlong, n: number): EdgeAlong {
  return { from: placeReversed(along.to, n), to: placeReversed(along.from, n) };
}

function areaLying(area: FlatArea, flips: Flips, size: Size): FlatArea {
  const out: FlatArea = { ...area, outer: ringLying(area.outer, flips, size) };
  if (area.holes) out.holes = area.holes.map((hole) => ringLying(hole, flips, size));
  return out;
}

/** A shape of the part laid in the plan as the material lies: its outlines turned, its heights as they are (they are above the bottom it lies on). */
export function regionLying<R extends Pick<DesignRegion, "outer" | "holes"> & { feature?: Feature }>(region: R, flips: Flips, size: Size): R {
  const out = { ...region, outer: ringLying(region.outer, flips, size), holes: region.holes.map((hole) => ringLying(hole, flips, size)) };
  if (region.feature?.areas) out.feature = { ...region.feature, areas: region.feature.areas.map((area) => areaLying(area, flips, size)) };
  // A bevel along part of the rim counts its places along the outer ring: they turn with it.
  const along = region.feature?.edge?.along;
  if (along && reversing(flips) && region.feature?.edge) out.feature = { ...(out.feature ?? region.feature), edge: { ...region.feature.edge, along: alongLying(along, region.outer.length) } };
  return out;
}

/**
 * The shapes of the drawing as a view of the face `face`, up as the material lies as `flips`, takes them: a part's shapes of that face
 * only, laid as the material lies; drawn shapes as they are. The same list where nothing is of another face and the lie is the first,
 * so that a project with no turn is drawn from what it always was.
 */
export function regionsLying<R extends DesignRegion>(regions: readonly R[], face: KeyFace, flips: Flips | null, size: Size): R[] {
  const turned = flips && !isFirstLie(flips) ? flips : null;
  if (!turned && regions.every((region) => faceOfShape(region.feature) === face)) return regions as R[];
  return regions.flatMap((region) => {
    if (!region.feature) return [region];
    if (faceOfShape(region.feature) !== face) return [];
    return [turned ? regionLying(region, turned, size) : region];
  });
}

/** A number tag as the material lies: its place in the plan turned; its height is the shape's own. */
export function tagLying(tag: ShapeTag, flips: Flips | null, size: Size): ShapeTag {
  if (!flips || isFirstLie(flips)) return tag;
  return { ...tag, x: flips[0] > 0 ? tag.x : size[0] - tag.x, y: flips[1] > 0 ? tag.y : size[1] - tag.y };
}
