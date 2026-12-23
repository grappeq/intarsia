// What the panel of a turn on the 4th axis works out: its facts, and the picture of the bar's section seen from the free end, the
// chuck behind, the front of the machine on the left. Free of the window.

import type { BarShape } from "../core/types";
import { isSlantAngle } from "../model/slant";

const UP: Record<number, string> = {
  0: "the face first up, as it first lay",
  90: "the back face",
  180: "the face first underneath",
  270: "the front face",
};

/** What is up once the bar is turned to `to`. */
export function upWords(to: number, bar: BarShape): string {
  if (bar === "round") return to === 0 ? "as it first lay" : `turned to ${to}°`;
  return UP[to] ?? `turned to ${to}°`;
}

/**
 * The facts under the picture. A suppressed turn lists only who does it, as a turn by hand does. `size` is width (along the bar),
 * depth and height as the bar lies after the turn, null where there is no drawing yet.
 */
export function axisFacts(to: number, bar: BarShape, size: readonly [number, number, number] | null, tailstock: boolean, suppressed: boolean): { label: string; text: string }[] {
  const done = { label: "Done", text: "by the machine, in the file" };
  if (suppressed) return [done];
  return [
    done,
    // At a slant no face is up.
    isSlantAngle(to) ? { label: "Turned", text: `to ${to}°` } : { label: "Up", text: upWords(to, bar) },
    ...(size ? [{ label: "As it lies", text: `${round(size[0])} long, ${round(size[1])} wide, ${round(size[2])} tall` }] : []),
    { label: "Tool travels", text: tailstock ? "above the bar's circle, the chuck and the tailstock" : "above the bar's circle and the chuck" },
  ];
}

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
