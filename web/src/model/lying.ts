// A part as the material lies once it is turned: the 3D view of a side that is not the first shows the part, its shapes and their
// number tags where that side sees them. The core's rotation of the first lie into a side (`StepSide.rotation`) is one of the 24 lies
// (model/lie.ts): each axis of the material as it lies runs along an axis of the first lie, the same way or end for end, and a point `p`
// of the first lie lies at `p` or `size - p` along it, as the core's `point_as_lying` has it. Free of the window and of the core, so that
// it can be tested.

import type { DesignRegion, EdgeAlong, FlatArea, Feature, Ring } from "../core/types";
import { FIRST_LIE, isLie, lieKey, mirrorsPlan, pageLaid, pointLying, sameLie, type Rot } from "./lie";
import { faceOfShape, ofShown, shownAngle, type KeyFace, type ShownFace } from "./shapeFaces";

export { pointLying };
import type { Shown } from "./shown";
import type { ShapeTag } from "./tiedLook";

/** The material's size as it first lay: along X, along Y and thick, mm. */
export type Size = readonly [number, number, number];

/**
 * The lie from the core's rotation row by row: null where it is not one of the 24, or not given. The first lie is the identity. A
 * rotation that is empty or short is none.
 */
export function lieOf(rotation: readonly (readonly number[])[] | undefined | null): Rot | null {
  return rotation && isLie(rotation) ? rotation : null;
}

/** True for the first lie, or none given: nothing is turned. */
export const isFirstLie = (lie: Rot | null | undefined): boolean => !lie || sameLie(lie, FIRST_LIE);

/** A text that says which lie, for what a scene is made of: empty for the first. */
export { lieKey };

/** A point of the plan, X and Y, as the material lies as `lie` (a lie with the face first up or underneath up, spun or not), `size` as it first lay. */
function planLying(lie: Rot, size: Size, x: number, y: number): [number, number] {
  const [px, py] = pointLying(lie, size, [x, y, 0]);
  return [px, py];
}

/**
 * The parts as the material lies as `flips`: each one's triangles with the part's place worked in (so that the part is at the origin),
 * turned with the material. The same list where the lie is the first; the winding of a triangle is kept, for a turn over is no mirror.
 */
export function shownLying(parts: readonly Shown[], lie: Rot | null, size: Size): Shown[] {
  if (!lie || isFirstLie(lie)) return [...parts];
  return parts.map((part) => {
    const out = new Float32Array(part.triangles.length);
    for (let i = 0; i + 2 < out.length; i += 3) {
      const [x, y, z] = pointLying(lie, size, [part.triangles[i] + part.at[0], part.triangles[i + 1] + part.at[1], part.triangles[i + 2] + part.at[2]]);
      out[i] = x;
      out[i + 1] = y;
      out[i + 2] = z;
    }
    return { id: part.id, triangles: out, at: [0, 0, 0] };
  });
}

/** A ring seen as the material lies: its points turned, and the ring turned round where the plan is mirrored, so that it winds as it did. */
function ringLying(ring: Ring, lie: Rot, size: Size): Ring {
  const turned = ring.map(([x, y]): [number, number] => planLying(lie, size, x, y));
  return reversing(lie) ? turned.reverse() : turned;
}

/** Whether a ring is turned round (the plan is mirrored, as with the face first underneath up): its places then count from the other end. */
const reversing = (lie: Rot): boolean => mirrorsPlan(lie);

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

function areaLying(area: FlatArea, lie: Rot, size: Size): FlatArea {
  const out: FlatArea = { ...area, outer: ringLying(area.outer, lie, size) };
  if (area.holes) out.holes = area.holes.map((hole) => ringLying(hole, lie, size));
  return out;
}

/** A shape of the part laid in the plan as the material lies: its outlines turned, its heights as they are (they are above the bottom it lies on). */
export function regionLying<R extends Pick<DesignRegion, "outer" | "holes"> & { feature?: Feature }>(region: R, lie: Rot, size: Size): R {
  const out = { ...region, outer: ringLying(region.outer, lie, size), holes: region.holes.map((hole) => ringLying(hole, lie, size)) };
  if (region.feature?.areas) out.feature = { ...region.feature, areas: region.feature.areas.map((area) => areaLying(area, lie, size)) };
  // A bevel along part of the rim counts its places along the outer ring: they turn with it.
  const along = region.feature?.edge?.along;
  if (along && reversing(lie) && region.feature?.edge) out.feature = { ...(out.feature ?? region.feature), edge: { ...region.feature.edge, along: alongLying(along, region.outer.length) } };
  return out;
}

const isAngle = (shown: ShownFace): shown is `a${number}` => shownAngle(shown) !== null;

/**
 * What the shapes of `face` are laid by where the material lies as `lie`, `size` as it first lay: the lie and the size of the page they
 * are kept on, so that a point of the page is laid with it as a point of the plan. Null where nothing is to be done to them: the first
 * lie, or a face whose page is the lie's own. The top and the bottom are kept on the drawing's page; an edge on its own (`pageLaid`).
 * Where `face` is not the face up, the shapes are not laid at all and `none` is true.
 */
export function shapesFrame(face: KeyFace, lie: Rot | null, size: Size): { frame: { lie: Rot; size: Size } | null; none: boolean } {
  if (!lie || isFirstLie(lie)) return { frame: null, none: false };
  const laid = pageLaid(face, lie, size);
  if (!laid) return { frame: null, none: true };
  return { frame: isFirstLie(laid.lie) ? null : laid, none: false };
}

/**
 * The shapes of the drawing as a view of the face `face`, up as the material lies as `lie`, takes them: a part's shapes of that face
 * only, laid as the material lies; drawn shapes as they are. The same list where nothing is of another face and the lie is the first,
 * so that a project with no turn is drawn from what it always was. At a slant (`face` an angle) the shapes of that angle, which are
 * kept in its page's frame and so are not turned, and no others.
 */
export function regionsLying<R extends DesignRegion>(regions: readonly R[], face: ShownFace, lie: Rot | null, size: Size): R[] {
  if (isAngle(face)) return regions.every((region) => ofShown(region.feature, face)) ? (regions as R[]) : regions.filter((region) => ofShown(region.feature, face));
  const { frame, none } = shapesFrame(face, lie, size);
  if (!frame && !none && regions.every((region) => faceOfShape(region.feature) === face)) return regions as R[];
  return regions.flatMap((region) => {
    if (!region.feature) return [region];
    if (none || faceOfShape(region.feature) !== face) return [];
    return [frame ? regionLying(region, frame.lie, frame.size) : region];
  });
}

/** A number tag as the material lies, its shape being of `face`: its place in the plan laid; its height is the shape's own. */
export function tagLying(tag: ShapeTag, face: ShownFace, lie: Rot | null, size: Size): ShapeTag {
  // At a slant the tag is on the angle's page already.
  if (isAngle(face)) return tag;
  const { frame } = shapesFrame(face, lie, size);
  if (!frame) return tag;
  const [x, y] = planLying(frame.lie, frame.size, tag.x, tag.y);
  return { ...tag, x, y };
}
