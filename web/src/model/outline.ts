// A placed model's outline as the drawing shows it. Free of the window, the
// reader and the core, so that it can be tested.

import type { Design, PlacedModel, Ring } from "../core/types";
import { stanceOf } from "./stance";

/** One piece of a part's outline from above: an outer ring, and the ways right through it. */
export interface Outline {
  outer: Ring;
  holes: Ring[];
}

/**
 * What a part's outline depends on, but for where the part lies: the model, the body, how it stands (side up and tilt) and how far it is turned. The
 * outline is worked out once for these and moved to where the part is, so that moving a part costs nothing.
 */
export function outlineKey(model: PlacedModel): string {
  return [model.fingerprint, model.body ?? "all", stanceOf(model), model.turn ?? 0].join("|");
}

/** The model as it would lie with the corner of its box on the stock's corner: what its outline is worked out for. */
export function atCorner(model: PlacedModel): PlacedModel {
  const { lift: _lift, ...rest } = model;
  return { ...rest, at: [0, 0] };
}

/**
 * The outline as a path of the drawing, which is in millimetres with Y down: `outlines` are those of the part at the stock's corner,
 * `at` where the part lies, `height` the stock's height. To be filled by the even-odd rule, so that the ways through show.
 */
export function outlinePath(outlines: Outline[], at: readonly [number, number], height: number): string {
  const ring = (points: Ring) => points.map(([x, y], i) => `${i === 0 ? "M" : "L"}${(x + at[0]).toFixed(3)} ${(height - y - at[1]).toFixed(3)}`).join("") + "Z";
  return outlines.map((piece) => ring(piece.outer) + piece.holes.map(ring).join("")).join("");
}

/** A box given in the stock's millimetres, x0, y0, x1, y1, as a path of the drawing. */
export function boxPath([x0, y0, x1, y1]: readonly [number, number, number, number], height: number): string {
  return `M${x0.toFixed(3)} ${(height - y0).toFixed(3)}L${x1.toFixed(3)} ${(height - y0).toFixed(3)}L${x1.toFixed(3)} ${(height - y1).toFixed(3)}L${x0.toFixed(3)} ${(height - y1).toFixed(3)}Z`;
}

/**
 * A drawing with the parts whose outline is known made into shapes of it, for a picture of the drawing: a part is then drawn as
 * what it is and not as the box round it. Such a part is taken out of the drawing's models, so that it is not drawn twice; one
 * whose outline is not known stays, and is drawn as its box. A part whose shapes are in the drawing is drawn by them, outline and
 * all, and is taken out too. `known` gives a part's outline, for the part at the stock's corner.
 * The drawing so made is for drawing only: it is not one to keep.
 */
export function partsAsShapes(design: Design, known: (model: PlacedModel) => Outline[] | undefined): Design {
  const models = design.models ?? [];
  if (models.length === 0) return design;
  let nextId = design.regions.reduce((most, region) => Math.max(most, region.id), -1) + 1;
  // A layer of their own, which no layer of the drawing hides.
  const layer = (design.layers ?? []).reduce((most, one) => Math.max(most, one.id), 0) + 1;
  const regions = [...design.regions];
  const left: PlacedModel[] = [];
  const drawn = new Set(design.regions.map((region) => region.feature?.model));
  for (const model of models) {
    // Its shapes are in the drawing: they draw it.
    if (drawn.has(model.id)) continue;
    const outlines = known(model);
    // Not known, or known to be nothing: the part is then drawn as the box round it, and not left out.
    if (!outlines?.length) {
      left.push(model);
      continue;
    }
    // From the stock's millimetres into the drawing's own numbers, which an old drawing may scale and mirror.
    const place = (ring: Ring): Ring => ring.map(([x, y]) => [design.mirror ? design.width - (x + model.at[0]) / design.scale : (x + model.at[0]) / design.scale, (y + model.at[1]) / design.scale]);
    for (const piece of outlines) regions.push({ id: nextId++, layer, outer: place(piece.outer), holes: piece.holes.map(place) });
  }
  if (left.length === models.length) return design;
  const { models: _all, ...rest } = design;
  return { ...rest, regions, ...(left.length > 0 ? { models: left } : {}) };
}
