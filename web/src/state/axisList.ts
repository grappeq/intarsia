// The words of the list of operations for a bar on the 4th axis: the heading of each side and the line that says how many sides
// the one file holds. Free of the window and of the core; the angle and the side of a step are the core's (`StepSide.angle`,
// `TimelineStep.side`). At a quarter angle the size is worked out from the stock as the headings of a turn by hand have it; at a slant
// it is the core's (`StepSide.size`), and nothing is said of it without one.

import type { BarShape, StockFile, StockTimeline } from "../core/types";
import { sizeLying } from "../model/lie";
import { coreAngle, isSlantAngle } from "../model/slant";
import { lieOfAngle } from "./axisTurn";
import { fmt } from "./model";

/** Where the origin of a bar on the axis is, said once, over side 1. */
export const AXIS_ORIGIN = "chuck end, on the axis";

const FACE_UP: Record<number, string> = { 90: "back face up", 180: "face first underneath up", 270: "front face up" };

/** How a bar at `angle` lies, for a heading: "as it first lay", "back face up"; of a round bar past side 1 "at 90°". */
export function axisLieWords(side: number, angle: number, bar: BarShape): string {
  if (side <= 1) return "as it first lay";
  if (bar === "round") return `at ${angle}°`;
  return angle === 0 ? "as it first lay" : (FACE_UP[angle] ?? `at ${angle}°`);
}

/** "200 × 40, 60 tall", of a round bar "200 long, 50 across": how large the bar is as it lies at `angle`, from its size as it first lay; null where that is not known. */
export function axisSizeWords(angle: number, stock: readonly [number, number, number] | undefined, said?: readonly [number, number, number] | null, bar?: BarShape): string | null {
  // A round bar has a length and is so far across, however it is turned.
  const words = ([long, wide, tall]: readonly [number, number, number], mm: (v: number) => string) => (bar === "round" ? `${mm(long)} long, ${mm(wide)} across` : `${mm(long)} × ${mm(wide)}, ${mm(tall)} tall`);
  // At a slant the page does not work the size out: it is said as the core says it, or not at all.
  if (isSlantAngle(angle)) return said ? words(said, slantMm) : null;
  if (!stock || !(stock[0] > 0 && stock[1] > 0)) return null;
  return words(sizeLying(lieOfAngle(angle), stock), fmt);
}

/** A length of a bar at a slant, to a tenth of a millimetre, as the mockup writes it. */
export const slantMm = (value: number): string => String(Math.round(value * 10) / 10);

/** The fields of a side's heading on the axis: the size and the origin are said of later sides and of side 1, one each. */
export function axisHeading(side: number, angle: number, bar: BarShape, stock?: readonly [number, number, number], said?: readonly [number, number, number] | null): { lie: string; size: string | null; origin: string } {
  return { lie: axisLieWords(side, coreAngle(angle), bar), size: side > 1 ? axisSizeWords(angle, stock, said, bar) : null, origin: side > 1 ? "" : AXIS_ORIGIN };
}

const COUNTS = ["", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];

/**
 * The quiet line under the list on the axis: "One file for all three sides: Bar-01-stock.cnc". Null where the list cuts from one side
 * only, and where a file is missing or not one to cut with: nothing untrue is said. More than one file is said as such.
 */
export function axisFileLine(result: Pick<StockTimeline, "files" | "steps">): string | null {
  const files: StockFile[] = result.files;
  if (files.length === 0 || files.some((f) => !f.built?.fileName || !f.complete || f.errors.length > 0)) return null;
  // The sides the files cut from: a turn cuts nothing and counts for none.
  const sides = new Set(result.steps.flatMap((s) => (s.file !== null && s.stats !== null && s.side ? [s.side.side] : [])));
  if (sides.size < 2) return null;
  const names = files.map((f) => f.built!.fileName).join(", ");
  const count = COUNTS[sides.size] ?? String(sides.size);
  if (files.length > 1) return `${files.length} files for ${sides.size === 2 ? "both" : `all ${count}`} sides: ${names}`;
  return `One file for ${sides.size === 2 ? "both" : `all ${count}`} sides: ${names}`;
}
