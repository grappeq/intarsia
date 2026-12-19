// What a build of a step after a turn says in places, taken back into the drawing's frame.
//
// The core builds a step that stands after a turn from the project as the material then lies (`as_it_lies`): a drawn point `x, y`
// of a drawing `w` wide and `h` deep comes to `w - x, y` after a turn about Y, to `x, h - y` after one about X, to `w - x, h - y`
// after both. What such a build says in x and y (its tabs, its narrow stretches, the outline it cuts) is in that frame. The drawing
// on the page, and the shapes an agent draws and is told of, are the material as it first lay; these functions take the places
// back, so that they lie over the shapes they belong to. The rule is its own inverse. Nothing here knows of the window.

import type { Built, BuiltTab, StepSide } from "../core/types";

/** Which of the two edges' directions the lie turns end for end, seen from above. */
export interface Flips {
  x: boolean;
  y: boolean;
}

/** The first lie, and any list with no turn: nothing is turned. */
export const NO_FLIPS: Flips = { x: false, y: false };

/**
 * The flips of a lie from its rotation (`StepSide.rotation`, row by row), as the core's `plan_flips` has them: null for a lie
 * that is not a turn over (the edges along X and Y are not where they were), which the core does not build either. A rotation
 * that is not given, or is empty, is the first lie.
 */
export function flipsOf(rotation: number[][] | undefined | null): Flips | null {
  if (!rotation || rotation.length < 3) return NO_FLIPS;
  const m = rotation;
  const plain = m[0][1] === 0 && m[0][2] === 0 && m[1][0] === 0 && m[1][2] === 0;
  return plain ? { x: m[0][0] < 0, y: m[1][1] < 0 } : null;
}

/** The flips of a step's lie, from the sides the core says; the first lie for a step the sides do not name. */
export function flipsOfStep(sides: StepSide[], stepId: string): Flips | null {
  return flipsOf(sides.find((s) => s.stepId === stepId)?.rotation);
}

/** True where nothing is turned: the places need no change. */
export const isFirstLie = (flips: Flips) => !flips.x && !flips.y;

/** A size, the width along X and the depth along Y, of the board a place is on. */
export interface Board {
  width: number;
  height: number;
}

type Pt = [number, number];

/** The drawing as it sits on the stock, the size the core turns places by (`Design::placed_size`). */
export const placedBoard = (design: { width: number; height: number; scale: number }): Board => ({
  width: design.width * design.scale,
  height: design.height * design.scale,
});

/** A place as the material lies, in the drawing's frame. The turn is its own inverse. */
export function pointBack(flips: Flips, board: Board, p: Pt): Pt {
  return [flips.x ? board.width - p[0] : p[0], flips.y ? board.height - p[1] : p[1]];
}

/**
 * A ring in the drawing's frame, keeping its winding: one flip alone is a mirror, which turns a ring's way round over, so the
 * points are taken in the other order. Two flips turn it half round and keep it.
 */
export function ringBack(flips: Flips, board: Board, ring: Pt[]): Pt[] {
  const back = ring.map((p) => pointBack(flips, board, p));
  return flips.x !== flips.y ? back.reverse() : back;
}

/** A tab in the drawing's frame: its outline and its middle. */
export function tabBack(flips: Flips, board: Board, tab: BuiltTab): BuiltTab {
  return { ...tab, outline: ringBack(flips, board, tab.outline), at: pointBack(flips, board, tab.at) };
}

/** The tabs of a build in the drawing's frame, on the board the file is cut on. */
export function tabsBack(flips: Flips, board: Board, tabs: BuiltTab[]): BuiltTab[] {
  return isFirstLie(flips) ? tabs : tabs.map((tab) => tabBack(flips, board, tab));
}

/** The narrow stretches of a build, each two points, in the drawing's frame. */
export function narrowBack(flips: Flips, board: Board, narrow: Built["narrow"]): Built["narrow"] {
  return isFirstLie(flips) ? narrow : narrow.map(([a, b]) => [pointBack(flips, board, a), pointBack(flips, board, b)]);
}

/** The outlines a build cuts, rings, in the drawing's frame. */
export function cuttableBack(flips: Flips, board: Board, cuttable: Built["cuttable"]): Built["cuttable"] {
  return isFirstLie(flips) ? cuttable : cuttable.map((ring) => ringBack(flips, board, ring));
}

/** What a build says in places, in the drawing's frame. */
export interface PlacesBack {
  tabs?: BuiltTab[];
  narrow: Built["narrow"];
  cuttable: Built["cuttable"];
}

/**
 * The places a build says, taken back into the drawing's frame: its tabs on the board the file is cut on (`built.stock`), its
 * narrow stretches and the outline it cuts on the base board, which is `drawing` placed on the stock. The same places for a step
 * on side 1 and for a list with no turn. Null where the lie is not one the core builds, so that nothing is drawn wrong.
 *
 * Not taken back: a problem's place, the file's lines and the box of a plug on its board (`piece`, `shapes`): those are of the file,
 * as the material lies.
 */
export function placesBack(flips: Flips | null, built: Built, drawing: Board): PlacesBack | null {
  if (!flips) return null;
  const board = { width: built.stock.width, height: built.stock.height };
  return {
    ...(built.tabs ? { tabs: tabsBack(flips, board, built.tabs) } : {}),
    narrow: narrowBack(flips, drawing, built.narrow),
    cuttable: cuttableBack(flips, drawing, built.cuttable),
  };
}
