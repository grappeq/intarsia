// Which side of the list shapes are picked for, and so which face of the material the 3D view shows and the shapes are of. A step that
// is open says it: its own side. With no step open, a switch above the view says it, and a new step goes to that side. Free of the
// window and of the core, so that it can be tested.

import type { Face, Step, StepSide, TurnStep } from "../core/types";
import { isByHand } from "../state/model";
import { isTurn } from "../state/turn";
import { isFirstLie, lieOf } from "./lying";
import { standing, upOf, type Rot } from "./lie";
import { lieBefore, lieWouldBe } from "../state/turnPanel";
import { faceUpAt, otherFaceComesUp, slantShown, type ShownFace } from "./shapeFaces";
import { coreAngle, isSlantAngle } from "./slant";

/** What the view shows: the side of the list, the face of the material it has up, and how the material lies. */
export interface PickView {
  side: number;
  face: Face;
  /** How the material lies as that side has it (one of the 24 lies), or null for the first lie. */
  lie: Rot | null;
  /** Set while a turn step is open: the lie is that turn's, worked out from the steps, and the view is of the material as it lies after it. */
  turn?: true;
  /** Set on a side of a bar on the axis at a slant, and while a turn to one is open: no face is up, and the shapes are those of this angle (`shownBy`). `face` is then not to be read. */
  angle?: number;
}

/** What the view shows the shapes of. */
export const shownBy = (view: PickView): ShownFace => (view.angle === undefined ? view.face : slantShown(view.angle));

/** The first side, as every list with no turn has it. */
export const FIRST_VIEW: PickView = { side: 1, face: "top", lie: null };

const viewOfSide = (side: StepSide): PickView => {
  if (side.face === null && side.angle !== undefined && isSlantAngle(side.angle)) return { side: side.side, face: "top", lie: null, angle: coreAngle(side.angle) };
  const lie = lieOf(side.rotation);
  if (!lie || side.face === null) return FIRST_VIEW;
  // The face first up or underneath up is shown as it lies, spun or not; a side on an edge by its own page (`components/EdgePage.tsx`), the
  // material as it stands. A rotation that is none of the 24, or that does not have the face up that the side says, is not shown.
  const fits = side.face === "top" || side.face === "bottom" ? standing(lie) : upOf(lie) === side.face;
  return fits ? { side: side.side, face: side.face, lie } : FIRST_VIEW;
};

/**
 * The sides the switch offers: side 1 always and then each side of the list that has a face to show (up to six), once a turn brings any
 * face but the first up, and none otherwise, as for a list with no turn that counts.
 */
export function switchSides(sides: readonly StepSide[]): number[] {
  if (!otherFaceComesUp(sides)) return [];
  // Side 1 is always one, whether or not a step stands on it (a list may open with the turn); then each side the view can show.
  return [...new Set([1, ...sides.filter((side) => viewOfSide(side) !== FIRST_VIEW).map((side) => side.side)])].sort((a, b) => a - b);
}

/**
 * What the view shows while a turn step is open: the material as it lies after that turn (where it would take it, if it is suppressed),
 * worked out here from the steps, so that it is right the moment a click is written and does not wait for the core's sides. The face up
 * is the one that lie has up, an edge included.
 */
export function turnView(sides: readonly StepSide[], steps: readonly Step[], step: Step & { task: TurnStep }): PickView {
  const side = sides.find((one) => one.stepId === step.id)?.side ?? 1;
  // At a slant of a bar on the axis there is no lie: the angle is said, as on a side at a slant.
  const to = step.task.to;
  if (to !== undefined && isSlantAngle(to)) return { side, face: "top", lie: null, turn: true, angle: coreAngle(to) };
  const lie = lieWouldBe(lieBefore(steps, step.id), step);
  return { side, face: upOf(lie), lie: isFirstLie(lie) ? null : lie, turn: true };
}

/** Whether a turn step is open (and the drawing is not being edited): the only time the 3D view shows the material as the turn leaves it. */
export const turnIsOpen = (steps: readonly Step[], activeStepId: string | null, arranging: boolean): boolean => {
  if (arranging) return false;
  const open = steps.find((step) => step.id === activeStepId);
  return open !== undefined && isTurn(open.task);
};

/**
 * What the 3D view shows and shapes are picked for. A step open, not one done by hand, says it by its own side; with none open, or
 * one done by hand, it is the side the switch is on (`choice`), and the first side where it is on none that the list has. A list with
 * no turn that counts shows the first side, whatever is asked.
 */
export function pickView(sides: readonly StepSide[], steps: readonly Step[], activeStepId: string | null, choice: number | null, withTurn = true): PickView {
  const open = steps.find((step) => step.id === activeStepId);
  // Only the 3D view follows an open turn (`withTurn`); the drawing and the pages are of the switch's side, as they were.
  if (withTurn && open && isTurn(open.task)) return turnView(sides, steps, open as Step & { task: TurnStep });
  if (sides.length === 0 || !otherFaceComesUp(sides)) return FIRST_VIEW;
  const active = steps.find((step) => step.id === activeStepId);
  if (active && !isByHand(active.task)) {
    const face = faceUpAt(sides, active.id, steps);
    // Where the step's side is known: its own; one the sides do not know yet lies as the step above it.
    const known = sides.find((side) => side.stepId === active.id);
    if (known) return viewOfSide(known);
    if (face === null) return FIRST_VIEW;
    const above = [...steps.slice(0, steps.indexOf(active))].reverse().map((step) => sides.find((side) => side.stepId === step.id)).find((side) => side !== undefined);
    return viewOfSide(above ?? sides[0]);
  }
  const chosen = choice === null ? undefined : sides.find((side) => side.side === choice && switchSides(sides).includes(side.side));
  return chosen ? viewOfSide(chosen) : FIRST_VIEW;
}

/**
 * Where in the list a new step goes for the side `side`: the end of that side's stretch, which is before the turn that ends it, and
 * the end of the list for the last side. A turn stays in the side it ends. The end of the list where the sides do not know the side.
 */
export function insertionIndex(steps: readonly Step[], sides: readonly StepSide[], side: number): number {
  const last = Math.max(0, ...sides.map((one) => one.side));
  if (sides.length === 0 || side >= last) return steps.length;
  const end = steps.findIndex((step) => isTurn(step.task) && sides.find((one) => one.stepId === step.id)?.side === side + 1);
  return end < 0 ? steps.length : end;
}

/** The side a new step goes to, for the switch on `choice` where it is offered. */
export function newStepSide(sides: readonly StepSide[], choice: number | null): number | null {
  const offered = switchSides(sides);
  return offered.length > 0 && choice !== null && offered.includes(choice) ? choice : offered.length > 0 ? 1 : null;
}
