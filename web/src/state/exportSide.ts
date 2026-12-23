// What the Export tab says under a file about the side it is cut from: the core's own numbers and words, put in a line. Nothing here
// knows of the window.

import type { StepSide, TurnAxis } from "../core/types";
import { fmt } from "./model";
import { originShort, type Origin } from "./origin";
import { lieOf } from "../model/lying";
import { coreAngle, isSlantRotation } from "../model/slant";
import { fileSide, onEdge, sizeOnSide } from "./sideWords";
import { turnWhat } from "./turnLine";
import type { TurnStep } from "../core/types";

/** The lines under a file: where the work origin is and, after a turn, the side and what depths count on. */
export interface FileSideLines {
  /** The first muted line, starting with its dot: "· side 2, turned over about Y · origin bottom left, top face". */
  head: string;
  /** The second muted line, or null: only after a turn, with Z0 on the top face. */
  depths: string | null;
}

/** True when a turn counts in the list, so that every file names its side (the core's `stretch`). */
export function listHasTurn(sides: StepSide[]): boolean {
  return sides.some((s) => s.stretch > 0);
}

/**
 * The lines for the file of a stretch whose first step is on `side`. A list with no turn gets the line it always had. Side 1 of a
 * list with a turn says it is side 1; a later side says its number and how the material lies, from the core.
 */
export function fileSideLines(
  side: StepSide | undefined,
  sides: StepSide[],
  origin: Origin,
  thickness: number,
  stock?: readonly [number, number, number],
): FileSideLines {
  const where = `origin ${originShort(origin)}`;
  if (!listHasTurn(sides)) return { head: `· ${where}`, depths: null };
  const number = side?.side ?? 1;
  if (number <= 1 || !side)
    return { head: `· side 1 · ${where}`, depths: null };
  const said = fileSide(side);
  const lie = lieOf(side.rotation);
  const size = onEdge(side) && lie ? sizeOnSide(side, lie, stock) : null;
  const standsTall = size ? `${fmt(size[2])} mm tall` : `${fmt(thickness)} mm thick`;
  return {
    head: `· ${said} · ${where}`,
    depths:
      origin.z === "top" && !isSlantRotation(side.rotation)
        ? `· depths count on material ${standsTall}`
        : null,
  };
}

/** What a step done by hand says beside its name: "by hand", and for a turn the line it is about. */
export function byHandWords(task: {
  type: string;
  about?: TurnAxis;
  angle?: number;
  moves?: TurnStep["moves"];
  to?: number;
}, side?: Pick<StepSide, "up" | "face"> & Partial<Pick<StepSide, "rotation" | "moves">>, suppressed = false): string {
  if (task.type !== "turn") return "by hand";
  if (task.to !== undefined) return `on the axis, to ${coreAngle(task.to)}°`;
  const what = turnWhat(task, side, suppressed);
  return what ? `by hand, ${what}` : "by hand";
}
