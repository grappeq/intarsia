// What the stock's settings show of a bar on the 4th axis: which sizes it has, the note under them, and where everything stands in
// the picture of the bar from the side. Free of the window.

import type { BarShape, MaterialHeld } from "../core/types";
import { fmt } from "../state/model";
import type { LengthName } from "../state/barWords";

export type BarSize = "length" | "width" | "thickness" | "diameter";

/** The sizes of a bar: a round one has no depth to type, its page being as deep as its diameter. */
export const barSizes = (shape: BarShape): BarSize[] => (shape === "round" ? ["length", "diameter"] : ["length", "width", "thickness"]);

const to3 = (v: number): number => Math.round(v * 1000) / 1000;

/** What the picture says of itself: what the bar is drawn between. */
export function barSideLabel(picture: Pick<BarPicture, "tailstock" | "secondChuck">): string {
  if (picture.secondChuck) return "The bar from the side, between the two chucks";
  return picture.tailstock ? "The bar from the side, between the chuck and the tailstock" : "The bar from the side, in the chuck";
}

/** The note under the picture: where the file's and the stock's zeros are. */
export const BAR_NOTE = "X 0 is at the jaws' tips. Y0 and Z0 are on the axis.";

export const PICTURE = { width: 340, height: 124, axis: 46, barStart: 70, barSpan: 200 } as const;
/** How wide the jaws are drawn where it is not known how far they take the bar in, and the most they are drawn. */
const JAWS_UNSAID = 14;
const JAWS_MOST = 40;

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Dimension {
  x0: number;
  x1: number;
  y: number;
  label: string;
}

export interface BarPicture {
  chuck: Box;
  jaws: Box;
  /** The stock: from the jaws' tips to what holds the far end, or to the bar's end. */
  bar: Box;
  /** The grey end of the bar in the jaws, before X 0: no stock. Null where how far they take it in is not known. */
  held: Box | null;
  /** The point at the bar's end and the body behind it: null where the free end is on no tailstock. */
  tailstock: { centre: string; body: Box } | null;
  /** The second chuck, the first one mirrored at the far end; null where none holds the bar. */
  secondChuck: { chuck: Box; jaws: Box; held: Box | null } | null;
  dimensions: Dimension[];
  /** The length is still to be said: the bar is as long as the page, and dashed. */
  unsaid: boolean;
}

export interface PictureOf {
  /** The material between the jaws, mm: the page's width while it is not said. */
  length: number;
  /** What the length is called where it is said; null while it is not. */
  name: LengthName | null;
  /** How far across the bar is seen from the side, mm: its thickness, or its diameter. */
  across: number;
  /** How far each chuck's jaws take the bar in past their tips, mm; null where not known. */
  grip: { chuck: number | null; secondChuck: number | null };
  tailstock: boolean;
  secondChuck: boolean;
}

/**
 * The picture of the bar as the core says it is held, `thickness` being the stock's and `seen` how far across it is seen where that
 * is another lying than the first: null where it is not on the axis or has no length.
 */
export function heldPicture(held: MaterialHeld, thickness: number, name: LengthName, seen?: number): BarPicture | null {
  if (held.held !== "axis" || held.length == null) return null;
  const far = held.noToolGoes;
  return barPicture({ length: held.length, name: held.lengthNotSaid ? null : name, across: seen ?? held.diameter ?? thickness, grip: held.jawsGrip ?? { chuck: null, secondChuck: null }, tailstock: !!far?.tailstock, secondChuck: !!far?.secondChuck });
}

/**
 * The bar from the side, to scale along its length from the jaws' tips. Its height is kept within the picture. Null for a bar with no
 * length.
 */
export function barPicture({ length, name, across, grip, tailstock, secondChuck }: PictureOf): BarPicture | null {
  if (!(Number.isFinite(length) && length > 0)) return null;
  const { barStart: x0, barSpan, axis } = PICTURE;
  const k = barSpan / length;
  const end = x0 + barSpan;
  const tall = Math.min(Math.max(across * 0.9, 12), 60);
  const top = axis - tall / 2;
  const wide = (mm: number | null) => (mm !== null && mm > 0 ? Math.min(Math.max(mm * k, 3), JAWS_MOST) : null);
  const [near, far] = [wide(grip.chuck), wide(grip.secondChuck)];
  const chuckWide = x0 - 18;
  const jaws = near ?? JAWS_UNSAID;
  const farJaws = far ?? JAWS_UNSAID;
  return {
    chuck: { x: 18, y: 8, width: chuckWide - jaws, height: 76 },
    jaws: { x: x0 - jaws, y: top - 5, width: jaws, height: tall + 10 },
    bar: { x: x0, y: top, width: barSpan, height: tall },
    held: near === null ? null : { x: x0 - near, y: top, width: near, height: tall },
    tailstock: tailstock ? { centre: `M${end} ${axis} l14 -9 v18 z`, body: { x: end + 14, y: axis - 16, width: 36, height: 32 } } : null,
    secondChuck: secondChuck
      ? {
          chuck: { x: end + farJaws, y: 8, width: chuckWide - farJaws, height: 76 },
          jaws: { x: end, y: top - 5, width: farJaws, height: tall + 10 },
          held: far === null ? null : { x: end, y: top, width: far, height: tall },
        }
      : null,
    dimensions: [{ x0, x1: end, y: 108, label: name === null ? "length not typed" : `${name} ${fmt(to3(length))}` }],
    unsaid: name === null,
  };
}
