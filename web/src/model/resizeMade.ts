// A cuboid or a cylinder the app made, made another size: its STEP file is written anew and takes the place of the old as a new
// version of a file does (replace.ts), but for the scale, which is 1 again, for where the part goes, and for one thing the core
// cannot tell of two files: that the shapes are the same ones, made larger or smaller along the file's axes. The present shapes
// are made so before they are matched to those found, so that a step keeps them however much the part changed. Free of the window,
// the reader, the store and the core, which it is given.

import type { DesignRegion, Face, Feature, FoundShape, PlacedModel, Project, Ring } from "../core/types";
import { modelBox } from "../state/arrange";
import { PAGE_LIE, pointFirst, pointLying } from "./lie";
import { sizeOfStock } from "./lyingAt";
import { MADE_SIZES, madeBox, madeFault, madeShape, madeShown, madeValues, type MadeShape, type MadeSize } from "./madeShape";
import { stepOfMade } from "./madeStep";
import { isOnAxis, putOnAxis } from "./onAxis";
import { replaceModel, type Replaced, type ReplaceAs, type Replacing } from "./replace";
import { SLACK } from "./roomBelow";
import { scaleOf } from "./scaledPart";
import { angleOfKey, faceOfShape } from "./shapeFaces";
import { pointAtAngle, pointFromAngle, sizeAtAngle } from "./slantLying";
import { standingPoint } from "./stance";
import { stockOf } from "./undersideThickness";

/** What is left under a part at the least when a size takes it down, mm: as for a scale (roomBelow.ts). */
const LEFT = 0.02;

const tidy = (mm: number) => Math.round(mm * 1e6) / 1e6 + 0;

/** The point of the part's box that stays where it is: X, Y and Z as fractions of it, from its left, front and bottom. */
export type Fractions = [number, number, number];

/** A point of the stock's frame as the material first lay: X, Y and the height above the bottom. */
type Map3 = (p: [number, number, number]) => [number, number, number];

/**
 * Where every point of the part as `before` has it is on the part of `after`'s place, its file's X, Y and Z made `times` as large:
 * along the file's own axes, so also where the part is tilted.
 */
function grown(before: PlacedModel, after: PlacedModel, times: [number, number, number]): Map3 {
  const middle = (model: PlacedModel) => {
    const [x0, y0, x1, y1] = modelBox(model);
    return [(x0 + x1) / 2, (y0 + y1) / 2, (model.lift ?? 0) + model.size[2] / 2];
  };
  const [from, to] = [middle(before), middle(after)];
  const turn = ((before.turn ?? 0) * Math.PI) / 180;
  const [sin, cos] = [Math.sin(turn), Math.cos(turn)];
  // Where the file's X, Y and Z point as the part stands, before it is turned about the upright axis.
  const axes = ([[1, 0, 0], [0, 1, 0], [0, 0, 1]] as [number, number, number][]).map(standingPoint(before));
  return ([x, y, z]) => {
    const [dx, dy] = [x - from[0], y - from[1]];
    const stood = [dx * cos + dy * sin, -dx * sin + dy * cos, z - from[2]];
    const own = axes.map((axis, i) => times[i] * (axis[0] * stood[0] + axis[1] * stood[1] + axis[2] * stood[2]));
    const [u, v, w] = [0, 1, 2].map((k) => own[0] * axes[0][k] + own[1] * axes[1][k] + own[2] * axes[2][k]);
    return [to[0] + u * cos - v * sin, to[1] + u * sin + v * cos, to[2] + w];
  };
}

/** A shape with every point of its rings and every height taken through `point`, which is of its own face's page. */
function mapped(region: DesignRegion, point: (x: number, y: number, h: number) => [number, number, number]): DesignRegion {
  const feature = region.feature!;
  const [x0, y0] = region.outer[0] ?? [0, 0];
  const ring = (points: Ring, h: number): Ring => points.map(([x, y]) => point(x, y, h).slice(0, 2) as [number, number]);
  const height = (h: number) => point(x0, y0, h)[2];
  const out: Feature = { ...feature, floor: height(feature.floor) };
  if (feature.top !== undefined) out.top = height(feature.top);
  if (feature.hole?.tip !== undefined) out.hole = { ...feature.hole, tip: height(feature.hole.tip) };
  if (feature.areas)
    out.areas = feature.areas.map((area) => ({
      ...area,
      outer: ring(area.outer, area.floor),
      ...(area.holes ? { holes: area.holes.map((one) => ring(one, area.floor)) } : {}),
      floor: height(area.floor),
      ...(area.top !== undefined ? { top: height(area.top) } : {}),
    }));
  return { ...region, outer: ring(region.outer, feature.floor), holes: region.holes.map((one) => ring(one, feature.floor)), feature: out };
}

/** What a part has one of seen from one side: its outline, and the shape of its slopes and curves. */
const ONE_A_SIDE: readonly string[] = ["outline", "surface"];

/** The side a shape is seen from, as its key says it, and its kind. */
const sideAndKind = (feature: Feature) => `${feature.key.includes(":") ? feature.key.slice(0, feature.key.indexOf(":")) : ""}|${feature.kind}`;

/** The one shape of a side and kind in `list`; undefined where there is none or more. */
function only<T extends { feature?: Feature }>(list: readonly T[], side: string): T | undefined {
  const same = list.filter((shape) => shape.feature && sideAndKind(shape.feature) === side);
  return same.length === 1 ? same[0] : undefined;
}

/**
 * The present shapes of a part as they would be once it is of `after`'s place, its file's axes made `times` as large. Where a side
 * has one outline or one shape of slopes, that one of those `found` of the new file is where it goes: such a shape is what is seen
 * of the part from there, its rings at no one height, so that its points alone cannot be carried.
 */
export function shapesGrown(
  old: DesignRegion[],
  before: PlacedModel,
  after: PlacedModel,
  project: Project,
  times: [number, number, number],
  found: readonly FoundShape[] = [],
): DesignRegion[] {
  const move = grown(before, after, times);
  const size = stockOf(project);
  const carried = (region: DesignRegion): DesignRegion => {
    if (!region.feature) return region;
    const angle = angleOfKey(region.feature.key);
    if (angle !== null) {
      // Into the frame as the material first lay, grown there, and back onto the bar turned.
      const first = sizeOfStock({ width: size[0], height: size[1], scale: 1 }, size[2]);
      const seen = sizeAtAngle(angle, first, project.base.bar === "round");
      return mapped(region, (x, y, h) => pointAtAngle(angle, first, seen, move(pointFromAngle(angle, first, seen, [x, y, h]))));
    }
    const face: Face | null = faceOfShape(region.feature);
    if (face === null) return region;
    if (face === "top") return mapped(region, (x, y, h) => move([x, y, h]));
    // Seen with the face underneath up, over the same X and Y, its heights from the material's other side.
    if (face === "bottom")
      return mapped(region, (x, y, h) => {
        const [a, b, z] = move([x, y, size[2] - h]);
        return [a, b, size[2] - z];
      });
    return mapped(region, (x, y, h) => pointLying(PAGE_LIE[face], size, move(pointFirst(PAGE_LIE[face], size, [x, y, h]))));
  };
  const kept = old.filter((region) => !region.feature?.lost);
  return old.map((region) => {
    const likely = carried(region);
    const feature = likely.feature;
    if (!feature || feature.lost || !ONE_A_SIDE.includes(feature.kind)) return likely;
    const there = only(found, sideAndKind(feature));
    if (!there || !only(kept, sideAndKind(feature))) return likely;
    const { floor, top } = there.feature;
    return { ...likely, outer: there.outer, holes: there.holes, feature: { ...feature, floor, ...(top !== undefined ? { top } : {}) } };
  });
}

/**
 * Makes the part `modelId`, a cuboid or a cylinder the app made, the size given, in mm of the shape itself, also where it is turned
 * or lies on another side: a size not named is as the part has it. The file is written anew, and `scale` is 1 again. The point of the
 * part's box that `about` names stays where it is in the stock; a part on the stock's bottom stays on it, and one off it is refused
 * a size that would reach it; one on the axis of a bar on the 4th axis stays on that axis. Name, side up, tilt and turn are kept, and the steps keep the part's shapes. One step to undo, none
 * where nothing changes. Fails, with nothing changed, for a part that is none of these, a size that is none, and as `replaceModel`.
 */
export async function resizeMade(to: Replacing, modelId: number, sizes: Partial<Record<MadeSize, number>>, about: Fractions): Promise<Replaced> {
  const before = to.project().design?.models?.find((model) => model.id === modelId);
  if (!before) throw new Error(`There is no part ${modelId}.`);
  const part = await to.partOf(before);
  if (!part) throw new Error(`The STEP file of "${before.name}" is not here. Bring it first.`);
  const made = part.made;
  if (!made) throw new Error(`"${before.name}" is not a cuboid or a cylinder made here: its sizes cannot be typed.`);
  const own: readonly string[] = MADE_SIZES[made.kind];
  const given = Object.fromEntries(Object.entries(sizes).filter(([, value]) => value !== undefined));
  const other = Object.keys(given).filter((name) => !own.includes(name));
  if (other.length > 0) throw new Error(`A ${made.kind} has no ${other.join(" or ")}: its sizes are ${own.join(", ")}.`);
  const shape: MadeShape = madeShape(made.kind, { ...madeValues(madeShown(made, scaleOf(before))), ...given });
  const fault = madeFault(shape);
  if (fault) throw new Error(fault);
  if (scaleOf(before) === 1 && JSON.stringify(shape) === JSON.stringify(made)) return { how: "same", text: `${before.name} is that size already: nothing changed.` };
  // How many times as large each axis of the file is, of the part as it is.
  const was = madeBox(made);
  const times = madeBox(shape).map((mm, i) => mm / (was[i] * scaleOf(before))) as [number, number, number];
  const as: ReplaceAs = {
    scale: 1,
    place: (wanted, was, project) => {
      const [x0, y0, x1, y1] = modelBox(was);
      const lift = was.lift ?? 0;
      // One on a bar's axis stays on it, whatever point is held: only along the bar does the point count. A part as high as
      // the bar or higher is on its bottom: of those only a cylinder lying along the bar counts as on the axis, and is so again
      // once it is thinner.
      const along = made.kind === "cylinder" && (was.up === "+x" || was.up === "-x") && !was.tilt && (was.turn ?? 0) % 180 === 0;
      if ((along || lift > SLACK) && isOnAxis(was, project)) {
        const [a0, , a1] = modelBox({ ...wanted, at: [0, 0] });
        const x = tidy(x0 + about[0] * (x1 - x0) - about[0] * (a1 - a0) - a0);
        return putOnAxis({ ...wanted, at: [x, wanted.at[1]] }, project.design!.height * project.design!.scale, project.base.thickness);
      }
      const held = [x0 + about[0] * (x1 - x0), y0 + about[1] * (y1 - y0), lift + about[2] * was.size[2]];
      // A part on the stock's bottom stays on it.
      const up = lift <= SLACK ? 0 : held[2] - about[2] * wanted.size[2];
      if (lift > SLACK && up < lift && up < LEFT)
        throw new Error(`"${was.name}" was not resized. At this size it reaches the stock's bottom. Hold a point lower down, or put it on the bottom first.`);
      const [a0, b0, a1, b1] = modelBox({ ...wanted, at: [0, 0] });
      const { lift: _lift, ...rest } = wanted;
      const at: [number, number] = [tidy(held[0] - about[0] * (a1 - a0) - a0), tidy(held[1] - about[1] * (b1 - b0) - b0)];
      return { ...rest, at, ...(up > SLACK ? { lift: tidy(up) } : {}) };
    },
    shapes: (old, before, wanted, project, found) => shapesGrown(old, before, wanted, project, times, found),
    dropped: (stale) => `${stale ? "The stock or the turns were" : "The part was"} changed meanwhile: "${before.name}" was not resized. Try again.`,
  };
  return replaceModel({ name: before.name, bytes: stepOfMade(shape) }, modelId, to, as);
}
