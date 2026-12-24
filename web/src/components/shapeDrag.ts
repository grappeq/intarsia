// The press on a shape or a part while the drawing is edited, and the plain drag it begins, which moves the selection. What is
// picked by it is `state/press.ts`'s.

import type { Design } from "../core/types";
import { dragBegins, pressDown, pressedOn, type Hold } from "../state/press";
import type { Action } from "../state/store";

/** A shape pressed, or while the drawing is edited a part: what it holds is in `hold`. `from` is where, in the picture. */
export type ShapePress = { kind: "shape"; x: number; y: number; hold: Hold; moved: boolean; from: [number, number] };

/** A press whose drag draws a box: on the empty stock. */
export type EmptyPress = { kind: "empty"; x: number; y: number; add: boolean; moved: boolean; from: [number, number] };

export type MoveGesture = { kind: "move"; dx: number; dy: number };

/** The press on the shape `region` or the part `part`, at `x`, `y` of the screen and `from` of the picture; null where it is on
 * neither. */
export function shapePress(
  design: Design,
  { region, part, add, selection, parts, x, y, from }: { region: number | null; part: number | null; add: boolean; selection: number[]; parts: number[]; x: number; y: number; from: [number, number] },
  dispatch: (action: Action) => void,
): ShapePress | null {
  const pressed = pressedOn(design, region, part);
  if (!pressed) return null;
  // Pressing on a shape or a part that is not selected picks it, so that it can be dragged at once.
  const down = pressDown(pressed, add, selection, parts);
  down.now.forEach(dispatch);
  return { kind: "shape", x, y, hold: down.hold, moved: false, from };
}

/** The press has become a drag: gives the press it goes on as, which is the plain move of the selection, or could be a box. A
 * mode that has a drag of its own takes that in its place. */
export function shapeDragBegins(press: ShapePress, dispatch: (action: Action) => void): ShapePress | EmptyPress {
  const begun = dragBegins(press.hold);
  press.hold = begun.hold;
  begun.now.forEach(dispatch);
  return press;
}

/** What a drag of what `hold` holds drags: the selection, with what was pressed, which may only just have been added to it. */
export function draggedWith({ on }: Hold, selection: readonly number[], parts: readonly number[]): { shapes: number[]; parts: number[] } {
  const and = (ids: readonly number[], here: boolean) => [...new Set(here ? [...ids, on.id] : ids)];
  return { shapes: and(selection, !on.part), parts: and(parts, on.part) };
}

/** The move of a drag by `dx`, `dy` mm of the board. */
export function moveGesture(dx: number, dy: number, straight: boolean): MoveGesture {
  // Shift keeps the move straight across or straight up.
  // Also when Shift was down at the press, which added the shape to the selection: the drag is still a move.
  if (straight) {
    if (Math.abs(dx) >= Math.abs(dy)) dy = 0;
    else dx = 0;
  }
  return { kind: "move", dx, dy };
}
