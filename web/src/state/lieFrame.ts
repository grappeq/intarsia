// What a build of a step after a turn says in places, taken back into the drawing's frame.
//
// The core builds a step that stands after a turn from the project as the material then lies (`as_it_lies`): a drawn point `x, y`
// of a drawing `w` wide and `h` deep comes to `w - x, y` after a turn about Y, to `x, h - y` after one about X, to `w - x, h - y`
// after both, to `h - y, x` spun a quarter on the bed (the lies of model/lie.ts). What such a build says in x and y (its tabs, its
// narrow stretches, the outline it cuts) is in that frame. The drawing on the page, and the shapes an agent draws and is told of, are
// the material as it first lay; these functions take the places back, so that they lie over the shapes they belong to. Nothing here
// knows of the window.
//
// Only the lies with the face first up or underneath up are taken back: with an edge up a build is of a part's shapes on that edge's
// page, whose frame the drawing has no place in, and nothing is drawn for it (`drawnLie` says none).

import type { Built, BuiltTab, StepSide } from "../core/types";
import { FIRST_LIE, isLie, mirrorsPlan, pointFirst, sameLie, standing, swapsAxes, type Rot } from "../model/lie";

/** The first lie, and any list with no turn: nothing is turned. */
export const NO_FLIPS: Rot = FIRST_LIE;

/**
 * The lie of a step from its rotation (`StepSide.rotation`, row by row), where the places of its build can be taken back into the
 * drawing: the first lie, a turn over, a spin on the bed, the face first underneath spun, which keep the face first up or the one
 * underneath up. Null for a lie with an edge up, whose build is on the edge's page and has no place in the drawing, and for a rotation
 * that is no lie. A rotation that is not given, or is empty, is the first lie.
 */
export function drawnLie(rotation: number[][] | undefined | null): Rot | null {
  if (!rotation || rotation.length < 3) return FIRST_LIE;
  return isLie(rotation) && standing(rotation) ? rotation : null;
}

/** The lie of a step, from the sides the core says; the first lie for a step the sides do not name. */
export function drawnLieOfStep(sides: StepSide[], stepId: string): Rot | null {
  return drawnLie(sides.find((s) => s.stepId === stepId)?.rotation);
}

/** True where nothing is turned: the places need no change. */
export const isFirstLie = (lie: Rot) => sameLie(lie, FIRST_LIE);

/** A size, the width along X and the depth along Y, of the board a place is on, as the board first lay. */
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

/** A place as the material lies, in the drawing's frame: `board` is the board as it first lay. The inverse of the core's `point_as_lying`. */
export function pointBack(lie: Rot, board: Board, p: Pt): Pt {
  const [x, y] = pointFirst(lie, [board.width, board.height, 0], [p[0], p[1], 0]);
  return [x, y];
}

/**
 * A ring in the drawing's frame, keeping its winding: where the plan is mirrored (the face first underneath up) a ring's way round
 * is turned over, so the points are taken in the other order. A turn that is no mirror keeps it.
 */
export function ringBack(lie: Rot, board: Board, ring: Pt[]): Pt[] {
  const back = ring.map((p) => pointBack(lie, board, p));
  return mirrorsPlan(lie) ? back.reverse() : back;
}

/** The board a file is cut on, as the material lies (`Built.stock`), as it first lay: its width and depth swap in a quarter spin. */
export const firstBoard = (lie: Rot, file: Board): Board => (swapsAxes(lie) ? { width: file.height, height: file.width } : { width: file.width, height: file.height });

/** The tabs a file leaves, on the board it is cut on (as the material lies), in the drawing's frame. */
export const tabsOfFile = (lie: Rot, file: Board, tabs: BuiltTab[]): BuiltTab[] => tabsBack(lie, firstBoard(lie, file), tabs);

/** A tab in the drawing's frame: its outline and its middle. */
export function tabBack(lie: Rot, board: Board, tab: BuiltTab): BuiltTab {
  return { ...tab, outline: ringBack(lie, board, tab.outline), at: pointBack(lie, board, tab.at) };
}

/** The tabs of a build in the drawing's frame, on the board the file is cut on, as it first lay. */
export function tabsBack(lie: Rot, board: Board, tabs: BuiltTab[]): BuiltTab[] {
  return isFirstLie(lie) ? tabs : tabs.map((tab) => tabBack(lie, board, tab));
}

/** The narrow stretches of a build, each two points, in the drawing's frame. */
export function narrowBack(lie: Rot, board: Board, narrow: Built["narrow"]): Built["narrow"] {
  return isFirstLie(lie) ? narrow : narrow.map(([a, b]) => [pointBack(lie, board, a), pointBack(lie, board, b)]);
}

/** The outlines a build cuts, rings, in the drawing's frame. */
export function cuttableBack(lie: Rot, board: Board, cuttable: Built["cuttable"]): Built["cuttable"] {
  return isFirstLie(lie) ? cuttable : cuttable.map((ring) => ringBack(lie, board, ring));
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
export function placesBack(lie: Rot | null, built: Built, drawing: Board): PlacesBack | null {
  if (!lie) return null;
  // The file's board is as the material lies; the places are taken back by the board as it first lay: its width and depth swap in a quarter spin.
  const board = firstBoard(lie, built.stock);
  return {
    ...(built.tabs ? { tabs: tabsBack(lie, board, built.tabs) } : {}),
    narrow: narrowBack(lie, drawing, built.narrow),
    cuttable: cuttableBack(lie, drawing, built.cuttable),
  };
}
