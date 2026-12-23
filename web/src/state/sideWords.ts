// The words a side is told in, short: how the material lies and how large it is as it lies. Free of the window and of the core; the
// lie is the core's own words (`StepSide.lie`), shortened, never made up here.

import type { StepSide } from "../core/types";
import { faceShort, sizeLying, standing, type Rot } from "../model/lie";
import { fmt } from "./model";

/** "tall" with an edge up, "thick" otherwise: how the third number of the size is called. */
export const heightWord = (lie: Rot): "tall" | "thick" => (standing(lie) ? "thick" : "tall");

/** "110 wide, 10 deep, 70 mm tall": the size as it lies, for the turn's panel. */
export function sizeFact(size: readonly [number, number, number], lie: Rot): string {
  return `${fmt(size[0])} wide, ${fmt(size[1])} deep, ${fmt(size[2])} mm ${heightWord(lie)}`;
}

/** "110 × 10, 70 tall" with an edge up, "110 × 70, 10 thick" else: the size as it lies, for a side's heading. */
export function sizeHeading(size: readonly [number, number, number], lie: Rot): string {
  return `${fmt(size[0])} × ${fmt(size[1])}, ${fmt(size[2])} ${heightWord(lie)}`;
}

/** Whether a side has an edge up: a lie of the 24 with neither the face first up nor the one underneath up. */
export const onEdge = (side: Pick<StepSide, "rotation"> | undefined): boolean => side?.rotation?.[2]?.[2] === 0;

/**
 * How the material lies, for the heading of a side. A side on an edge says it in the core's words for where it ends up, shortened
 * to what a line holds: "front edge up, face first underneath at the front". Any other lie says what it always said: the core's
 * words up to the colon, "turned over about Y", and "as laid down" for the first lie.
 */
export function lieHeading(lie: string | null, onAnEdge: boolean): string {
  if (!lie) return "as laid down";
  const [head, ...rest] = lie.split(":");
  if (onAnEdge && rest.length > 0) {
    const ends = rest.join(":").trim().replace(/(^|, )the /g, "$1").replace(/\bnow /g, "").replace(/\.$/, "");
    if (ends !== "") return ends;
  }
  return head.trim() === "" ? "as laid down" : head.trim();
}

/**
 * How large the material lies on a side: worked out from the stock's size as it first lay when that is known (the core is asked without the
 * drawing, so its `size` may not know the stock), else the core's own.
 */
export function sizeOnSide(side: Pick<StepSide, "size"> | undefined, lie: Rot, stock?: readonly [number, number, number]): [number, number, number] | null {
  return stock && stock[0] > 0 && stock[1] > 0 ? sizeLying(lie, stock) : (side?.size ?? null);
}

/** The size for the heading of a side: only for a side on an edge, where the size as it lies differs from the stock's; else null. */
export function headingSize(side: Pick<StepSide, "rotation" | "size"> | undefined, lie: Rot | null, stock?: readonly [number, number, number]): string | null {
  const size = side && lie && onEdge(side) ? sizeOnSide(side, lie, stock) : null;
  return size && lie ? sizeHeading(size, lie) : null;
}

/** The Export tab's words for a file's side: "side 2 · front edge up" for an edge up (the core's face words), else "side 2, turned over about Y". */
export function fileSide(side: Pick<StepSide, "side" | "lie" | "rotation" | "up" | "face">): string {
  const up = side.up ?? side.face;
  if (onEdge(side) && up) return `side ${side.side} · ${faceShort(up)} up`;
  const lie = side.lie ? lieHeading(side.lie, false) : "";
  return lie !== "" && lie !== "as laid down" ? `side ${side.side}, ${lie}` : `side ${side.side}`;
}
