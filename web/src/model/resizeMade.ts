// A cuboid or a cylinder the app made, made another size: its STEP file is written anew and takes the place of the old as a new
// version of a file does (replace.ts), but for the scale, which is 1 again, for where the part goes, and for one thing the core
// cannot tell of two files: that the shapes are the same ones, made larger or smaller along the file's axes. The present shapes
// are made so before they are matched to those found, so that a step keeps them however much the part changed. Free of the window,
// the reader, the store and the core, which it is given.

import type { DesignRegion, Face, Feature, PlacedModel, Project, Ring } from "../core/types";
import { modelBox } from "../state/arrange";
import { PAGE_LIE, pointFirst, pointLying } from "./lie";
import { MADE_SIZES, madeFault, madeShape, madeShown, madeValues, type MadeShape, type MadeSize } from "./madeShape";
import { stepOfMade } from "./madeStep";
import { replaceModel, type Replaced, type ReplaceAs, type Replacing } from "./replace";
import { SLACK } from "./roomBelow";
import { scaleOf } from "./scaledPart";
import { faceOfShape } from "./shapeFaces";
import { stockOf } from "./undersideThickness";

/** What is left under a part at the least when a size takes it down, mm: as for a scale (roomBelow.ts). */
const LEFT = 0.02;

const tidy = (mm: number) => Math.round(mm * 1e6) / 1e6 + 0;

/** The point of the part's box that stays where it is: X, Y and Z as fractions of it, from its left, front and bottom. */
export type Fractions = [number, number, number];

/** A point of the stock's frame as the material first lay: X, Y and the height above the bottom. */
type Map3 = (p: [number, number, number]) => [number, number, number];

/** Where every point of the part as `before` has it is on the part of `after`'s size and place: larger or smaller along its own axes. */
function grown(before: PlacedModel, after: PlacedModel): Map3 {
  const middle = (model: PlacedModel) => {
    const [x0, y0, x1, y1] = modelBox(model);
    return [(x0 + x1) / 2, (y0 + y1) / 2];
  };
  const [from, to] = [middle(before), middle(after)];
  const turn = ((before.turn ?? 0) * Math.PI) / 180;
  const [sin, cos] = [Math.sin(turn), Math.cos(turn)];
  const [sx, sy, sz] = [0, 1, 2].map((i) => after.size[i] / before.size[i]);
  return ([x, y, z]) => {
    const [dx, dy] = [x - from[0], y - from[1]];
    const [u, v] = [(dx * cos + dy * sin) * sx, (-dx * sin + dy * cos) * sy];
    return [to[0] + u * cos - v * sin, to[1] + u * sin + v * cos, (after.lift ?? 0) + (z - (before.lift ?? 0)) * sz];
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

/**
 * The present shapes of a part as they would be once it is of `after`'s size and place. A shape of a slant angle of a bar is left as
 * it is: its page is not one the part's sizes are told on.
 */
export function shapesGrown(old: DesignRegion[], before: PlacedModel, after: PlacedModel, project: Project): DesignRegion[] {
  const move = grown(before, after);
  const size = stockOf(project);
  return old.map((region) => {
    if (!region.feature) return region;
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
  });
}

/**
 * Makes the part `modelId`, a cuboid or a cylinder the app made, the size given, in mm of the shape itself, also where it is turned
 * or lies on another side: a size not named is as the part has it. The file is written anew, and `scale` is 1 again. The point of the
 * part's box that `about` names stays where it is in the stock; a part on the stock's bottom stays on it, and one off it is refused
 * a size that would reach it. Name, side up, tilt and turn are kept, and the steps keep the part's shapes. One step to undo, none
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
  const as: ReplaceAs = {
    scale: 1,
    place: (wanted, was) => {
      const [x0, y0, x1, y1] = modelBox(was);
      const lift = was.lift ?? 0;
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
    shapes: shapesGrown,
    dropped: (stale) => `${stale ? "The stock or the turns were" : "The part was"} changed meanwhile: "${before.name}" was not resized. Try again.`,
  };
  return replaceModel({ name: before.name, bytes: stepOfMade(shape) }, modelId, to, as);
}
