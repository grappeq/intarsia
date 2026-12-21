// The arrows of a turn's panel while the picture swings: a click made during a swing is queued behind it, never dropped. Each queued
// arrow turns the lie the earlier ones come to, and writes the fields of the whole turn at the end of its own swing. Free of the window.

import type { TurnStep } from "../core/types";
import { afterArrow, type Arrow, type Rot } from "../model/lie";
import { arrowFields } from "./turnPanel";

type Fields = Pick<TurnStep, "about" | "angle" | "moves">;

/** One arrow to swing: from which lie, the fields the step has after it, and the fields it had before (for Undo). */
export interface Swing {
  arrow: Arrow;
  from: Rot;
  fields: Fields;
  was: Fields;
}

/** Where the queue ends: the lie after its last arrow and the fields it writes. Null where nothing is queued. */
export type Tail = { lie: Rot; fields: Fields } | null;

/**
 * The swing a click on `arrow` makes. With nothing queued (`tail` null) it turns the lie the step has now, `now`, from the fields it has,
 * `has`; behind queued arrows it turns the lie they come to. `before` is the lie before the step.
 */
export function planSwing(tail: Tail, before: Rot, now: Rot, has: Fields, arrow: Arrow): { swing: Swing; tail: NonNullable<Tail> } {
  const from = tail ? tail.lie : now;
  const fields = arrowFields(before, from, arrow);
  return { swing: { arrow, from, fields, was: tail ? tail.fields : has }, tail: { lie: afterArrow(from, arrow), fields } };
}

/** The queue after a click: the swing joins the end, and the one at the front is the one now swinging. */
export const queued = (queue: readonly Swing[], swing: Swing): Swing[] => [...queue, swing];
