// A part's shapes of an edge hang on the edge's page: the material seen from above once the one quarter turn that brings the edge up is
// done (`PAGE_LIE`), kept as the core finds them there. A point of the part is on the page where `pointLying` takes it, so that a shape's
// place on the page and its height are each a coordinate of the part, as it stands in the material as it first lay, or the stock's size
// less one. So a part moved or lifted moves its shapes by as much along the page's axes, a stock made larger moves those that lie from
// its far side, and a part turned in its place has other shapes altogether: found again. Free of the window and the core; held against
// the core's own find by `edgeShapesCore.test.ts`.

import type { Face, Feature, FlatArea, PlacedModel, Ring } from "../core/types";
import { modelBox } from "../state/arrange";
import { featureRaised } from "./featureHeights";
import { PAGE_LIE, pointLying } from "./lie";

type Vec = readonly [number, number, number];

/** The four edges of the material, as the core names them. */
export const EDGES: readonly Face[] = ["front", "right", "back", "left"];

/** The least a lift or a height is taken to be: the core's `SLACK` in `turn/place.rs`. */
const SLACK = 1e-6;

/** What a step of the first lie's frame (the part moved by `by`, X and Y along the stock and Z up) is on `face`'s page: the page's X, Y and the height. */
export const onPage = (face: Face, by: Vec): [number, number, number] => pointLying(PAGE_LIE[face], [0, 0, 0], by);

/** How far a point of `face`'s page moves when the stock, `from` large as it first lies (width, depth, thickness), is made `to` large. */
export function pageShift(face: Face, from: Vec, to: Vec): [number, number, number] {
  const [a, b] = [pointLying(PAGE_LIE[face], from, [0, 0, 0]), pointLying(PAGE_LIE[face], to, [0, 0, 0])];
  return [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
}

type Shape = { outer: Ring; holes: Ring[]; feature?: Feature };

/** A shape of an edge's page moved by `by`: its outline, the outlines of the levels it keeps, and every height. */
export function edgeShifted<S extends Shape>(shape: S, by: Vec): S {
  if (by[0] === 0 && by[1] === 0 && by[2] === 0) return shape;
  const ring = (points: Ring): Ring => points.map(([x, y]) => [x + by[0], y + by[1]]);
  const out: S = { ...shape, outer: ring(shape.outer), holes: shape.holes.map(ring) };
  if (!shape.feature) return out;
  const feature = featureRaised(shape.feature, by[2]);
  if (feature.areas) feature.areas = feature.areas.map((area): FlatArea => ({ ...area, outer: ring(area.outer), ...(area.holes ? { holes: area.holes.map(ring) } : {}) }));
  return { ...out, feature };
}

/** Why a part has no shapes seen from an edge, as the core says it: tilted, turned in its place by other than whole quarter turns, or not standing inside the material with that edge up. */
export type Unseen = "tilted" | "turned" | "outside";

/**
 * Whether the part, placed as `model` says in a material `size` large as it first lies, can be seen from `face`, an edge: the core's
 * `lying` for a lie that stands the material on an edge. Null where it can.
 */
export function edgeUnseen(model: Pick<PlacedModel, "at" | "size" | "turn" | "lift" | "tilt">, face: Face, size: Vec): Unseen | null {
  if (model.tilt) return "tilted";
  const turn = model.turn ?? 0;
  if (Math.abs(turn - 90 * Math.round(turn / 90)) > 1e-9) return "turned";
  const lift = model.lift ?? 0;
  if (lift + model.size[2] > size[2] + SLACK) return "outside";
  const [x0, y0, x1, y1] = modelBox(model as PlacedModel);
  // The axis of the material as it first lay that comes to stand upright: the part is to lie within it.
  const along = PAGE_LIE[face][2].findIndex((v) => v !== 0);
  const [low, high] = [[x0, y0, lift], [x1, y1, lift + model.size[2]]];
  return low[along] < -SLACK || high[along] > size[along] + SLACK ? "outside" : null;
}
