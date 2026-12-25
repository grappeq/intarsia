// What the stock's settings show of a bar on the 4th axis: which sizes it has, the note under them, and where everything stands in
// the picture of the bar from the side. Free of the window.

import type { BarShape, MaterialHeld } from "../core/types";
import { fmt } from "../state/model";

export type BarSize = "length" | "width" | "thickness" | "diameter";

/** The sizes of a bar: a round one has no depth to type, its page being as deep as its diameter. */
export const barSizes = (shape: BarShape): BarSize[] => (shape === "round" ? ["length", "diameter"] : ["length", "width", "thickness"]);

const to3 = (v: number): number => Math.round(v * 1000) / 1000;

/** What the picture says of itself: what the bar is drawn between. */
export function barSideLabel(picture: Pick<BarPicture, "tailstock" | "secondChuck">): string {
  if (picture.secondChuck) return "The bar from the side, between the two chucks";
  return picture.tailstock ? "The bar from the side, between the chuck and the tailstock" : "The bar from the side, in the chuck";
}

/** The note under the free end: how much is in the jaws, where that is said and more than nothing, and where Y0 and Z0 are. */
export function barNote(inChuck: number | null | undefined): string {
  const held = inChuck != null && inChuck > 0 ? `The other ${fmt(to3(inChuck))} mm are in the jaws. ` : "";
  return `${held}Y0 and Z0 are on the axis.`;
}

export const PICTURE = { width: 340, height: 124, axis: 46, barStart: 70, barSpan: 200 } as const;
/** How wide the jaws are drawn while it is not said how much of the bar is in them. */
const JAWS_UNSAID = 14;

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
  bar: Box;
  /** The stretch of the bar in the jaws: null while it is not said, or nothing of it is. */
  held: Box | null;
  /** The point at the bar's end and the body behind it: null where the free end is on no tailstock. */
  tailstock: { centre: string; body: Box } | null;
  /** The second chuck, the first one mirrored at the far end; null where none holds the bar. */
  secondChuck: { chuck: Box; jaws: Box; held: Box | null } | null;
  dimensions: Dimension[];
}

export interface PictureOf {
  /** The bar's length, mm. */
  length: number;
  /** How much of it is in the jaws, mm; null or left out where it is not said. */
  inChuck?: number | null;
  /** How far across the bar is seen from the side, mm: its thickness, or its diameter. */
  across: number;
  tailstock: boolean;
  /** A second chuck at the far end, and how much of the bar is in its jaws, mm; `holds` null where that is not said. */
  secondChuck?: { holds: number | null } | null;
}

/**
 * The picture of the bar as the core says it is held, `thickness` being the stock's and `seen` how far across it is seen where that
 * is another lying than the first: null where it is not on the axis or has no length.
 */
export function heldPicture(held: MaterialHeld, thickness: number, seen?: number): BarPicture | null {
  if (held.held !== "axis" || held.length == null) return null;
  const far = held.noToolGoes;
  return barPicture({ length: held.length, inChuck: held.inChuck, across: seen ?? held.diameter ?? thickness, tailstock: !!far?.tailstock, secondChuck: far?.secondChuck });
}

/**
 * The bar from the side, to scale along its length: it begins inside the chuck, at the face the jaws are drawn from. Its height is
 * kept within the picture. Null for a bar with no length.
 */
export function barPicture({ length, inChuck, across, tailstock, secondChuck }: PictureOf): BarPicture | null {
  if (!(Number.isFinite(length) && length > 0)) return null;
  const { barStart: x0, barSpan, axis } = PICTURE;
  const k = barSpan / length;
  const end = x0 + barSpan;
  const tall = Math.min(Math.max(across * 0.9, 12), 60);
  const top = axis - tall / 2;
  const said = inChuck != null;
  const grip = said ? Math.min(Math.max(inChuck, 0), length) * k : 0;
  const dimensions: Dimension[] = [];
  const farHolds = secondChuck?.holds ?? null;
  const farGrip = farHolds === null ? 0 : Math.min(Math.max(farHolds, 0), length) * k;
  if (said) {
    dimensions.push({ x0, x1: x0 + grip, y: 96, label: fmt(to3(inChuck)) });
    // With both chucks' stretches said, what is free is between their jaws, not all that is past the first.
    if (farHolds === null) {
      dimensions.push({ x0: x0 + grip, x1: end, y: 96, label: `${fmt(to3(length - inChuck))} sticks out` });
    } else {
      const free = to3(length - inChuck - farHolds);
      if (free > 0) dimensions.push({ x0: x0 + grip, x1: end - farGrip, y: 96, label: `${fmt(free)} free` });
      if (farHolds > 0) dimensions.push({ x0: end - farGrip, x1: end, y: 96, label: fmt(to3(farHolds)) });
    }
  }
  dimensions.push({ x0, x1: end, y: 114, label: `Length ${fmt(to3(length))}` });
  const chuckWide = x0 - 18;
  let far: BarPicture["secondChuck"] = null;
  if (secondChuck) {
    const jaws = farHolds === null ? JAWS_UNSAID : Math.max(farGrip, 3);
    far = {
      chuck: { x: end, y: 8, width: chuckWide, height: 76 },
      jaws: { x: end - jaws, y: top - 5, width: jaws, height: tall + 10 },
      held: farGrip > 0 ? { x: end - farGrip, y: top, width: farGrip, height: tall } : null,
    };
  }
  return {
    chuck: { x: 18, y: 8, width: chuckWide, height: 76 },
    jaws: { x: x0, y: top - 5, width: said ? Math.max(grip, 3) : JAWS_UNSAID, height: tall + 10 },
    bar: { x: x0, y: top, width: barSpan, height: tall },
    held: grip > 0 ? { x: x0, y: top, width: grip, height: tall } : null,
    tailstock: tailstock ? { centre: `M${end} ${axis} l14 -9 v18 z`, body: { x: end + 14, y: axis - 16, width: 36, height: 32 } } : null,
    secondChuck: far,
    dimensions,
  };
}
