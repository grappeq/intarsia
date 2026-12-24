// A part lifted off the stock's bottom that a scaling makes reach below it is put down on it. How it lay before is kept here, so that
// made smaller again it goes back up, and is not taken for one that was stood on the bottom: its cuts would be deeper by the lift.
// Kept while the page is open, for the part as the scaling left it; one tilted, lifted or stood otherwise since is another matter.

import type { PlacedModel } from "../core/types";
import { scaleOf } from "./scaledPart";

/** How a part stood before it was put down: its lift and its height, mm. */
export interface Stood {
  lift: number;
  height: number;
}

const kept = new Map<string, Stood>();
/** The parts kept at most, the oldest forgotten first. */
const MOST = 100;

/** The part as a scaling left it, wherever it was moved or turned to on the bed. */
const nameOf = (project: string, model: PlacedModel): string =>
  JSON.stringify([project, model.id, model.fingerprint, model.body ?? null, model.up, model.tilt ?? null, scaleOf(model), model.lift ?? 0]);

/** How a part that a scaling put down stood before; undefined for any other. */
export const stoodBefore = (project: string, model: PlacedModel): Stood | undefined => kept.get(nameOf(project, model));

export function keepStood(project: string, model: PlacedModel, stood: Stood): void {
  const name = nameOf(project, model);
  kept.delete(name);
  kept.set(name, stood);
  if (kept.size > MOST) kept.delete(kept.keys().next().value!);
}

/**
 * The lift of a part that stood as `stood`, once it is `height` high, with the place `share` of its height up, from 0 at its bottom
 * to 1 at its top, kept as high as it was. Below 0 where the part does not fit so, and is put down.
 */
export const liftFrom = (stood: Stood, share: number, height: number): number => stood.lift + share * (stood.height - height);
