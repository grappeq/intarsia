// What a turn step says of itself in a line, short: "By hand, about Y" for a turn over about X or Y, "By hand, as it first lay" for a
// turn that brings the material back to how it first lay, "By hand, spin it a quarter left" for a spin on the bed, whatever face is up
// (the core's words for the move), and for any other where the material ends up, in the core's words for the face ("By hand, front edge up"). A turn that is
// suppressed says where it would take the material. Which face is up is the core's to say (`stepSides`); before it has, a turn that is
// no turn over says no more than "By hand". Free of the window and of the core.

import type { StepSide, TurnStep } from "../core/types";
import { FIRST_LIE, faceShort, overAbout, sameLie, upOf } from "../model/lie";
import { axisTurnWords, isAxisTurn } from "./axisTurn";
import { turnLies } from "./turnLies";
import { coreAngle } from "../model/slant";

type Fields = Pick<TurnStep, "about" | "angle" | "moves" | "to">;
type Said = Pick<StepSide, "up" | "face"> & Partial<Pick<StepSide, "rotation" | "moves">>;

/** The core's words for the moves of a spin, each up to its colon and said small: "spin it a quarter left". Null where it has not said. */
function spinWords(side: Partial<Pick<StepSide, "moves">>): string | null {
  const words = (side.moves ?? []).map((m) => m.words.split(":")[0].trim()).filter((w) => w !== "");
  return words.length > 0 ? words.map((w) => w.charAt(0).toLowerCase() + w.slice(1)).join(", ") : null;
}

/**
 * What a turn is, after "by hand, ": the line it is about for a turn over, else where it ends up (where it would take the material, for
 * a suppressed one); null where that is not known.
 */
export function turnWhat(task: Fields, side?: Said, suppressed = false): string | null {
  // A turn on the 4th axis is not done by hand: nothing follows "by hand" of it (`turnLine` says it).
  if (isAxisTurn(task)) return null;
  const over = overAbout(task);
  if (over) return `about ${over.toUpperCase()}`;
  if (!side) return null;
  const lies = turnLies(task, side, suppressed);
  if (lies) {
    if (sameLie(lies.after, FIRST_LIE)) return "as it first lay";
    // No change of lie: it lies as it lay above the step.
    if (sameLie(lies.after, lies.before)) return "as it lay";
    const up = upOf(lies.after);
    // The face up stays up and the material is spun on the bed: what it did, not which face is up.
    return up === upOf(lies.before) ? (spinWords(side) ?? "spun on the bed") : `${faceShort(up)} up`;
  }
  // The core has given no rotation: its face up, where it is not the face first up (a spin or a return it cannot tell from here).
  const up = suppressed ? undefined : (side.up ?? side.face);
  return up && up !== "top" ? `${faceShort(up)} up` : null;
}

/** The list's line for a turn: "By hand, about Y", "By hand, front edge up", "By hand" where nothing more is known, or "On the axis, to 90°". */
export function turnLine(task: Fields, side?: Said, suppressed = false): string {
  if (isAxisTurn(task)) return axisTurnWords(task.to);
  const what = turnWhat(task, side, suppressed);
  return what ? `By hand, ${what}` : "By hand";
}

/**
 * A turn in words, as an agent is told of it: the core's (`StepSide.turn`: "turned over about Y", "turned a quarter about X: the edge at
 * the front comes up"); where the core has not said it, "turned over about X" for a turn over and no more than "turned by hand" for any
 * other, which is made up of nothing.
 */
export function turnInWords(task: Fields, side?: Pick<StepSide, "turn">): string {
  if (isAxisTurn(task)) return side?.turn ?? `turned to ${coreAngle(task.to)}°`;
  const over = overAbout(task);
  return side?.turn ?? (over ? `turned over about ${over.toUpperCase()}` : "turned by hand");
}
