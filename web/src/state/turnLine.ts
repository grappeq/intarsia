// What a turn step says of itself in a line, short: "By hand, about Y" for a turn over about X or Y, and for any other where the
// material ends up, in the core's words for the face ("By hand, front edge up"). Which face is up is the core's to say (`stepSides`);
// before it has, a turn that is no turn over says no more than "By hand". Free of the window and of the core.

import type { StepSide, TurnStep } from "../core/types";
import { faceShort, overAbout } from "../model/lie";

/** What a turn is, after "by hand, ": the line it is about for a turn over, else where it ends up; null where that is not known. */
export function turnWhat(task: Pick<TurnStep, "about" | "angle" | "moves">, side?: Pick<StepSide, "up" | "face">): string | null {
  const over = overAbout(task);
  if (over) return `about ${over.toUpperCase()}`;
  const up = side?.up ?? side?.face;
  if (!up) return null;
  // A spin on the bed leaves the face first up where it was.
  return up === "top" ? "face first up again" : `${faceShort(up)} up`;
}

/** The list's line for a turn: "By hand, about Y", "By hand, front edge up", or "By hand" where nothing more is known. */
export function turnLine(task: Pick<TurnStep, "about" | "angle" | "moves">, side?: Pick<StepSide, "up" | "face">): string {
  const what = turnWhat(task, side);
  return what ? `By hand, ${what}` : "By hand";
}

/**
 * A turn in words, as an agent is told of it: the core's (`StepSide.turn`: "turned over about Y", "turned a quarter about X: the edge at
 * the front comes up"); where the core has not said it, "turned over about X" for a turn over and no more than "turned by hand" for any
 * other, which is made up of nothing.
 */
export function turnInWords(task: Pick<TurnStep, "about" | "angle" | "moves">, side?: Pick<StepSide, "turn">): string {
  const over = overAbout(task);
  return side?.turn ?? (over ? `turned over about ${over.toUpperCase()}` : "turned by hand");
}
