// Turning one part to three angles about a point, through the core: a part that then stands another way has its shapes written
// anew, one turned about the upright axis alone has them carried, either way as one step to undo. Free of the window, the reader,
// the store and the core, which it is given, so that it can be tested.

import type { PlacedModel } from "../core/types";
import { shapesOf } from "./features";
import { inDrawing, withModel } from "./place";
import { seenBy } from "./replace";
import { rewriteShapes, type Writing, type Written } from "./rewrite";
import { sameStance } from "./stance";
import type { Angles } from "./turnAngles";

/** A point of the stock, mm from its lower left corner and above its bottom. */
export type About = [number, number, number];

/** What turning a part works with: as writing its shapes, with the core's `modelTurned`. */
export interface Turning extends Writing {
  turned(model: PlacedModel, angles: Angles, about: About, stands: boolean): Promise<{ placed: PlacedModel; about: About }>;
}

/**
 * What came of turning a part: as writing its shapes, and where the point it was turned about now is, to be given to the next
 * turn about the same point of the part.
 */
export type PartTurn = Exclude<Written, { how: "written" }> | (Extract<Written, { how: "written" }> & { about: About });

/** The least a lift is: the core's `SLACK` in `turn/place.rs`. A part lifted no more stands on the stock's bottom. */
const SLACK = 1e-6;

/** The part as it lay, standing as it did, at the place, turn and lift of `to`. */
function carriedTo(model: PlacedModel, to: PlacedModel): PlacedModel {
  const { turn: _turn, lift: _lift, ...rest } = model;
  return { ...rest, at: to.at, ...(to.turn ? { turn: to.turn } : {}), ...(to.lift ? { lift: to.lift } : {}) };
}

/**
 * Turns part `modelId` to `angles`, degrees about the stock's X, then Y, then Z from how its file has it, not rounded, with the
 * point `about` of it kept where it is. A part that stands on the stock's bottom stands on it after, and with `down` it is put
 * there wherever it was. A part changed while this was under way is left as it is, and so is one whose shapes are found anew where
 * the stock or the turns they are seen by changed (`seenBy`).
 */
export async function turnPart(to: Turning, modelId: number, angles: Angles, about: About, down = false): Promise<PartTurn> {
  const project = to.project();
  const before = project.design?.models?.find((model) => model.id === modelId);
  if (!before) return { how: "failed", why: `There is no part ${modelId}.` };
  const was = JSON.stringify(before);
  const unchanged = (model: PlacedModel | undefined) => model !== undefined && JSON.stringify(model) === was;
  let got: { placed: PlacedModel; about: About };
  try {
    got = await to.turned(before, angles, about, down || (before.lift ?? 0) <= SLACK);
  } catch (error) {
    return { how: "failed", why: error instanceof Error ? error.message : String(error) };
  }
  // Another project opened meanwhile can have a part just like it under the same id.
  if (to.project().id !== project.id || !unchanged(to.project().design?.models?.find((model) => model.id === modelId))) return { how: "dropped" };
  if (!sameStance(before, got.placed)) {
    // Shapes found for the stock, or the turns, as they were before a change meanwhile are not written.
    const seen = seenBy(to.project());
    const change: Turning["change"] = (update) => to.change((now) => (seenBy(now) === seen ? update(now) : now));
    const written = await rewriteShapes({ ...to, change }, modelId, (model) => {
      if (!unchanged(model)) throw new Error("The part changed meanwhile.");
      return got.placed;
    });
    return written.how === "written" ? { ...written, about: got.about } : written;
  }
  const next = carriedTo(before, got.placed);
  let fits = false;
  const after = await to.change((now) => {
    if (now.id !== project.id || !unchanged(now.design?.models?.find((model) => model.id === modelId))) return now;
    fits = true;
    // A turn to where it is already is no step to undo.
    const same = next.at[0] === before.at[0] && next.at[1] === before.at[1] && (next.turn ?? 0) === (before.turn ?? 0) && (next.lift ?? 0) === (before.lift ?? 0);
    return same ? now : inDrawing(now, (design) => withModel(design, modelId, () => next));
  });
  const model = after.design?.models?.find((one) => one.id === modelId);
  if (!fits || !model || !after.design) return { how: "dropped" };
  return { how: "written", model, shapes: shapesOf(after.design, modelId).filter((region) => !region.feature?.lost).length, lost: [], about: got.about };
}
