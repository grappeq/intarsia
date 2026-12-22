// The places that still join a part to the rest of the stock, as the 3D view rings them when it is looked at straight down.
//
// The core says each place in the drawing's frame, the first lie (`models[].stillJoined.list[].at`). The 3D view lies in the frame of
// the side up at the point of the list shown, so each place is brought there with the turns of that side (state/lieFrame.ts).
// Free of the window, so that it can be tried. The shapes below are read from the core's answer through a structure of their own.

import { NO_FLIPS, drawnLie, type Board } from "../state/lieFrame";
import { PERHAPS, furthest, toWords } from "./between";
import { pointLying, type Rot } from "./lie";

/** One place that joins a part, as the core's `stillJoined.list` gives it; only what the ring needs. */
export interface JoinPlace {
  kind?: "tab" | "other";
  /** The middle of the place, mm, in the drawing's frame (the first lie). */
  at: [number, number];
  /** The thickest it holds by, mm. */
  thickest?: number;
  /** Of a tab: what is left of it where a later step cut into it, mm; null or missing where it stands as cut. */
  left?: number | null;
  /** Of a tab cut into: the side that cut into it; missing where it stands as cut. */
  cutIntoFrom?: number;
  /** How far the thickest, the thinnest and what is left of a tab are said to, mm; missing where exact. */
  thickestSaidTo?: number;
  saidTo?: number;
  thinnest?: number;
  leftSaidTo?: number;
  perhapsCutThrough?: boolean;
}

/** A part as the core's timeline says it, as far as the rings go. */
export interface JoinedModel {
  stillJoined?: { list?: JoinPlace[] } | null;
}

/** A ring on the view: which place of which part it is, where it is on the stock as the side up sees it, and what it says. */
export interface JoinRing {
  /** The part's index among the drawing's models. */
  model: number;
  /** The place's index in the part's `stillJoined.list`. */
  place: number;
  /** Mm from the stock's lower left corner, in the frame of the side up. */
  at: [number, number];
  /** "0.4 mm". */
  label: string;
}

/** Which place of which part a row of the part's table asks to have ringed. */
export interface RingedPlace {
  model: number;
  place: number;
}

/** A thickness as a ring says it: up to two decimals, and one at least ("1.0 mm", "0.36 mm"). */
export function thicknessLabel(mm: number): string {
  const rounded = Math.round(mm * 100) / 100;
  return `${Number.isInteger(rounded) ? rounded.toFixed(1) : String(rounded)} mm`;
}

/** What a place holds by as the ring says it: what is left of a tab cut into (as the table says it), else the thickest. Null where neither is known. */
export function placeThickness(place: JoinPlace): number | null {
  if (place.kind === "tab" && place.cutIntoFrom !== undefined && typeof place.left === "number" && Number.isFinite(place.left)) return place.left;
  return typeof place.thickest === "number" && Number.isFinite(place.thickest) ? place.thickest : null;
}

/** What a ring says of a place: its thickness, how far that is said to, and that it is perhaps cut through. */
export function placeLabel(place: JoinPlace): string {
  const thickness = placeThickness(place);
  if (thickness === null) return "";
  const left = place.kind === "tab" && place.cutIntoFrom !== undefined && thickness === place.left;
  // A thickest no thicker than the thinnest is the same figure, said to the further of the two.
  const same = place.thinnest !== undefined && Math.abs(thickness - place.thinnest) < 0.005;
  const saidTo = left ? place.leftSaidTo : same ? furthest(place.thickestSaidTo, place.saidTo) : place.thickestSaidTo;
  const perhaps = place.perhapsCutThrough || (left && saidTo !== undefined && thickness > 0 && thickness <= saidTo);
  return `${thicknessLabel(thickness)}${toWords(saidTo)}${perhaps ? PERHAPS : ""}`;
}

/** A place of the first lie as the material lies: the core's `point_as_lying`. `board` is the drawing placed on the stock, as it first lay. */
function placeLying(lie: Rot, board: Board, at: [number, number]): [number, number] {
  const [x, y] = pointLying(lie, [board.width, board.height, 0], [at[0], at[1], 0]);
  return [x, y];
}

/**
 * The rings of every place that joins a part, in the frame of the side up. `lie` is that side's (`sideUpLie`); null for a
 * lie with an edge up, which rings nothing. A list with no turn, or a part with nothing said, gives none.
 */
export function ringsOf(models: JoinedModel[] | undefined | null, lie: Rot | null, board: Board): JoinRing[] {
  if (!lie || !models) return [];
  const rings: JoinRing[] = [];
  models.forEach((model, m) => {
    (model.stillJoined?.list ?? []).forEach((place, p) => {
      if (!place || !Array.isArray(place.at) || !Number.isFinite(place.at[0]) || !Number.isFinite(place.at[1])) return;
      rings.push({ model: m, place: p, at: placeLying(lie, board, place.at), label: placeLabel(place) });
    });
  });
  return rings;
}

/**
 * The lie of the side that is up at point `at` of the list (0 is the fresh stock, k the stock after step k): the lie of the last
 * step at or before it that names one, the first lie where none does. Null where an edge is up.
 */
export function sideUpLie(steps: { side?: { rotation: number[][] } | null }[] | undefined, at: number): Rot | null {
  for (let i = Math.min(at, steps?.length ?? 0) - 1; i >= 0; i--) {
    const side = steps?.[i]?.side;
    if (side) return drawnLie(side.rotation);
  }
  return NO_FLIPS;
}

/** How far from straight down the camera may be and still be looking straight down, degrees. */
export const STRAIGHT_DOWN = 15;

/** Whether the camera looks straight down at its target from above, within `within` degrees. */
export function straightDown(position: ArrayLike<number>, target: ArrayLike<number>, within = STRAIGHT_DOWN): boolean {
  const [x, y, z] = [position[0] - target[0], position[1] - target[1], position[2] - target[2]];
  const length = Math.hypot(x, y, z);
  if (!(length > 0) || z <= 0) return false;
  return (Math.acos(Math.min(1, z / length)) * 180) / Math.PI <= within;
}

/** Whether a ring is the one a row asked for. */
export function isRinged(ring: JoinRing, ringed: RingedPlace | null | undefined): boolean {
  return !!ringed && ring.model === ringed.model && ring.place === ringed.place;
}

/**
 * The rings to make at point `at` of the list: what still joins a part is said of the end of the list, so a point before it has none.
 * `steps` is the list's steps (0 is the fresh stock, k the stock after step k, the end is `steps.length`).
 */
export function ringsAtPoint(
  models: JoinedModel[] | undefined | null,
  steps: { side?: { rotation: number[][] } | null }[] | undefined,
  at: number,
  board: Board,
): JoinRing[] {
  if (at !== (steps?.length ?? 0)) return [];
  return ringsOf(models, sideUpLie(steps, at), board);
}

/** Whether a ring is drawn: every one while the difference is compared with the part, else only the one a row of the table asked for. */
export function ringVisible(ring: JoinRing, ringed: RingedPlace | null | undefined, comparing: boolean): boolean {
  return comparing || isRinged(ring, ringed);
}
