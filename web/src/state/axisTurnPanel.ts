// What the panel of a turn on the 4th axis works out: its facts, and the picture of the bar's section seen from the free end, the
// chuck behind, the front of the machine on the left. Free of the window.

import type { BarShape, FarEnd } from "../core/types";
import type { StepSide } from "../core/types";
import { sameLie, type Rot } from "../model/lie";
import { lieOf } from "../model/lying";
import { isSlantAngle, saidOfStep } from "../model/slant";
import { slantMm } from "./axisList";
import { lieOfAngle } from "./axisTurn";

const UP: Record<number, string> = {
  0: "the face first up, as it first lay",
  90: "the back face",
  180: "the face first underneath",
  270: "the front face",
};

/** What is up once the bar is turned to `to`. */
export function upWords(to: number, bar: BarShape): string {
  if (bar === "round") return to === 0 ? "as it first lay" : `turned to ${to}°`;
  if (UP[to]) return UP[to];
  // At a slant no face is up: it is between the two it lies between.
  const k = Math.floor(to / 90);
  return `between ${BETWEEN[k]} and ${BETWEEN[k + 1]}`;
}

/** The four faces about the bar in the order a growing angle brings them up, and the first again. */
const BETWEEN = ["the face first up", "the back face", "the face first underneath", "the front face", "the face first up"];

/**
 * The core's side of an open turn, where it has answered for the angle the turn leaves the bar at: `to`, or for a suppressed turn
 * `angleBefore`, at which it lies as `before`. An answer for an earlier angle is none, so that nothing is said from it.
 */
export function sideOfTurn<S extends Pick<StepSide, "face" | "angle" | "size" | "rotation">>(side: S | undefined, to: number, angleBefore: number, before: Rot, suppressed: boolean): S | undefined {
  if (!side) return undefined;
  const angle = suppressed ? angleBefore : to;
  if (isSlantAngle(angle)) return saidOfStep(side).angle === angle ? side : undefined;
  const lie = lieOf(side.rotation);
  return lie && sameLie(lie, suppressed ? before : lieOfAngle(to)) ? side : undefined;
}

/** What the tool travels above, by what holds the bar's far end. */
const travels = (farEnd: FarEnd): string =>
  farEnd === "tailstock" ? "above the bar's circle, the chuck and the tailstock" : farEnd === "chuck" ? "above the bar's circle and both chucks" : "above the bar's circle and the chuck";

/**
 * The facts under the picture. A suppressed turn lists only who does it, as a turn by hand does. `size` is width (along the bar),
 * depth and height as the bar lies after the turn, null where there is no drawing yet.
 */
export function axisFacts(to: number, bar: BarShape, size: readonly [number, number, number] | null, tailstock: boolean, suppressed: boolean, farEnd: FarEnd = "tailstock"): { label: string; text: string }[] {
  const done = { label: "Done", text: "by the machine, in the file" };
  if (suppressed) return [done];
  const mm = isSlantAngle(to) ? slantMm : round;
  return [
    done,
    { label: "Up", text: upWords(to, bar) },
    ...(size ? [{ label: "As it lies", text: bar === "round" ? `${mm(size[0])} long, ${mm(size[1])} across` : `${mm(size[0])} long, ${mm(size[1])} wide, ${mm(size[2])} tall` }] : []),
    { label: "Tool travels", text: travels(tailstock ? farEnd : "none") },
  ];
}

/**
 * The bounds of "Turn to": any angle from 0 up to, not at, 360. One within a thousandth of 360 is taken, and is 0 as the core keeps it.
 */
export const TURN_TO = { min: 0, max: 360 - 1e-9 };
export const TURN_TO_UNUSABLE = "Type an angle from 0 to 359.999.";

const round = (value: number) => String(Math.round(value * 1000) / 1000);

export const SECTION = { width: 300, height: 220, cx: 150, cy: 122 };
/** The radius the circle swept is drawn with, and that of the chuck behind, in the picture's units: the mockup's. */
const SWEPT = 68;
const CHUCK = 92;

export type Point = [number, number];

export interface Section {
  /** The bar's corners, in order: a rectangle turned. Null for a round bar. */
  corners: Point[] | null;
  /** The edge of the face first up, turned with the bar. Null for a round bar. */
  face: [Point, Point] | null;
  /** A round bar: how large it is drawn, and where its top, as it first lay, is now. */
  round: { r: number; dot: Point } | null;
  /** The circle the bar sweeps, and the chuck behind, radii. The chuck is a backdrop, not to the bar's scale. */
  swept: number;
  chuck: number;
  /** Where the tool's lower end is drawn: over the circle. */
  toolBottom: number;
}

/** What the picture is drawn from, mm. `width` and `thickness` are of a rectangular bar as it first lay. */
export interface SectionSizes {
  bar: BarShape;
  width: number;
  thickness: number;
  swept: number;
}

/**
 * The bar's section turned to `angle`, degrees. A growing angle turns the picture against the clock: at 90 the face first up is at the
 * front (left) and the back face is up, as the core has it.
 */
export function sectionOf(sizes: SectionSizes, angle: number): Section {
  const { cx, cy } = SECTION;
  const swept = sizes.swept / 2;
  const k = SWEPT / Math.max(swept, 1e-9);
  const a = (angle * Math.PI) / 180;
  const cos = Math.cos(a);
  const sin = Math.sin(a);
  // `u` to the back of the machine (right on screen), `v` up, mm, turned by the angle.
  const at = (u: number, v: number): Point => [tidy(cx + k * (u * cos - v * sin)), tidy(cy - k * (u * sin + v * cos))];
  const top = { swept: SWEPT, chuck: CHUCK, toolBottom: cy - SWEPT - 10 };
  if (sizes.bar === "round") {
    // The swept circle is the bar itself.
    return { ...top, corners: null, face: null, round: { r: SWEPT, dot: at(0, swept) } };
  }
  const w = sizes.width / 2;
  const t = sizes.thickness / 2;
  return { ...top, round: null, corners: [at(-w, t), at(w, t), at(w, -t), at(-w, -t)], face: [at(-w, t), at(w, t)] };
}

const tidy = (value: number) => Math.round(value * 100) / 100 + 0;
