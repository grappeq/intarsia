// Where a part goes when its model is first brought into a project. Free of
// the window, the reader and the core, so that it can be tested.

import type { Design, PlacedModel, Up } from "../core/types";
import { thinnest } from "./turn";

/** The stock left round a part when the page is made from the part, mm: what a DXF, which has no page either, is given. */
export const PAGE_MARGIN = 5;

/**
 * The size of the box round a model as it stands with `up` up, from its size along the axes of its file: along x, along y and its
 * height. The six turns only change which axis is which, as the core's `Up::stand` has them.
 */
export function stoodSize([x, y, z]: readonly [number, number, number], up: Up): [number, number, number] {
  if (up === "+z" || up === "-z") return [x, y, z];
  if (up === "+y" || up === "-y") return [x, z, y];
  return [z, y, x];
}

/** A model as it comes from the reader, as far as placing it needs it. */
export interface NewModel {
  fingerprint: string;
  /** The name of the file. */
  name: string;
  /** Its size along the file's x, y and z, mm. */
  size: readonly [number, number, number];
}

/**
 * A model placed in a drawing for the first time: stood on its thinnest side, on the stock's bottom, in the middle of the page. A
 * project without a drawing gets a page from the part, with a margin round it. Gives the drawing with the model in it, and the model.
 */
export function placeNew(model: NewModel, design: Design | null): { design: Design; placed: PlacedModel } {
  const up = thinnest(model.size);
  const size = stoodSize(model.size, up);
  const page: Design = design ?? { sourceName: model.name, width: size[0] + 2 * PAGE_MARGIN, height: size[1] + 2 * PAGE_MARGIN, scale: 1, mirror: false, regions: [] };
  const models = page.models ?? [];
  const placed: PlacedModel = {
    id: models.reduce((most, other) => Math.max(most, other.id), 0) + 1,
    fingerprint: model.fingerprint,
    name: model.name,
    up,
    // In the middle of the page. A part larger than the page then hangs over it evenly, which the core's checks say.
    at: [(page.width * page.scale - size[0]) / 2, (page.height * page.scale - size[1]) / 2],
    size,
  };
  return { design: { ...page, models: [...models, placed] }, placed };
}
