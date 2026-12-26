// Which kinds of step can take a part's shapes, and where. After a turn over a step on a part's shapes is built from the shapes as
// the side it stands on sees them, for pockets, contours, drilling, threads and chamfers; facing, sawing off and locating holes on
// a part's shapes are refused in words (`turn::refusals`). Inlays take none of a part's shapes, with a turn or without. One place
// for the screen to ask, so that it can leave the control out, with the core's words for the reason. Free of the window.

import type { StepType } from "../core/types";

/** The kinds of step that are built on a part's shapes after a turn: the core's `refusals`. */
const BUILT_AFTER_A_TURN: readonly StepType[] = ["pocket", "contour", "drill", "thread", "chamfer", "finish"];

/** What the core says of a step of a kind not built on a part's shapes after a turn (`turn::refusals`). */
export const NOT_BUILT_AFTER_A_TURN = "A step of this kind on the part's shapes after a turn is not built yet: draw the shapes, or move the step above the turn.";

/** What the core says of a glue-up, a sawing off or an inlay's step with an edge up (`unbuilt::ON_EDGE`). */
export const NOT_ON_EDGE = "The material stands on an edge here: a glue-up, a sawing off and an inlay's steps are made with the face first up or the one underneath up.";

/** What is said of an inlay given a part's shapes, with a turn or without (`chooseShape`). */
export const INLAY_TAKES_NO_PART = "An inlay is for drawn shapes. Draw it over the part, as on any stock.";

/** What is said of a step that has no shapes of its own: a turn, a glue-up, a sawing of an inlay. */
export const TAKES_NO_SHAPES = "A step of this kind has no shapes.";

/** Whether a kind of step can take a part's shapes where it stands, and where not, why, in words. */
export type Takes = { ok: true } | { ok: false; why: string };

/**
 * Whether a step of a kind can take a part's shapes. `afterTurn`: a turn that counts stands above the step, so that it is cut from
 * the second side or a later: only the kinds the core builds there (`BUILT_AFTER_A_TURN`) take them; before every turn, any kind
 * that takes a part's shapes at all does. `onEdge`: the side is one the material stands on an edge for, where the core refuses a
 * glue-up and a sawing off too (`NOT_ON_EDGE`); facing is refused there as after any turn.
 */
export function partShapesTaken(type: StepType, afterTurn: boolean, onEdge = false): Takes {
  if (type === "vcarve" || type === "flat") return { ok: false, why: INLAY_TAKES_NO_PART };
  if (onEdge && (type === "glue" || type === "saw")) return { ok: false, why: NOT_ON_EDGE };
  if (type === "turn" || type === "glue" || type === "saw") return { ok: false, why: type === "saw" && afterTurn ? NOT_BUILT_AFTER_A_TURN : TAKES_NO_SHAPES };
  if (afterTurn && !BUILT_AFTER_A_TURN.includes(type)) return { ok: false, why: NOT_BUILT_AFTER_A_TURN };
  return { ok: true };
}
