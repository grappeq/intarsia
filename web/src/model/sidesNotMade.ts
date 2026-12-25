// Why a side at a slant was not checked, where it is that no step there could be made. The core names such a side in
// `notCheckedOn` like one whose part or bar was not at hand: a step that cannot be made leaves the stock as it was, and once the bar
// has turned away with nothing cut at that angle the core keeps no view of it to hold against the part. The timeline's steps tell the
// two apart. On a face or an edge the core keeps the view all the same and checks the side. Free of the window.

import type { PartChecked, StockTimeline } from "../core/types";
import { coreAngle } from "./slant";

/** Of the sides not checked for that reason, by number: the steps of the side that could not be made. */
export type NotMade = ReadonlyMap<number, readonly string[]>;

export const NONE_NOT_MADE: NotMade = new Map();

/**
 * The sides at a slant named as not checked where every step that cuts at that angle, on whatever side, could not be made: each with
 * its own such steps, named by `nameOf`. A side where any step at its angle was made is left to the core's other reason.
 */
export function sidesNotMade(result: Pick<StockTimeline, "steps">, part: Pick<PartChecked, "sides" | "notCheckedOn">, nameOf: (stepId: string) => string): NotMade {
  const out = new Map<number, string[]>();
  const unchecked = new Set(part.notCheckedOn ?? []);
  for (const side of part.sides ?? []) {
    if (side.face !== null || side.angle === undefined || !(side.notChecked || unchecked.has(side.side))) continue;
    const angle = coreAngle(side.angle);
    // A turn on the axis is of the side it turns to and cuts nothing.
    const cutting = (result.steps ?? []).filter((step) => !step.byHand && !step.suppressed && step.side?.face === null && !step.side.turnsOnAxis && step.side.angle !== undefined && coreAngle(step.side.angle) === angle);
    if (cutting.length === 0 || !cutting.every((step) => (step.errors?.length ?? 0) > 0)) continue;
    const own = cutting.filter((step) => step.side!.side === side.side);
    if (own.length > 0) out.set(side.side, own.map((step) => nameOf(step.stepId)));
  }
  return out;
}
