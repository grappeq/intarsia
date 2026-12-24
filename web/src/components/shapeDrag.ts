// The press on a shape or a part while the drawing is edited, and what a drag of it becomes. What is picked by it is
// `state/press.ts`'s; a drag that moves the selection is a mode's.

import type { Design } from "../core/types";
import { pressDrags, pressHold, pressedOn, type Hold } from "../state/press";

/** A shape pressed, or while the drawing is edited a part: what it holds is in `hold`. `from` is where, in the picture. `shift` is
 * whether Shift was held at the press. */
export type ShapePress = { kind: "shape"; x: number; y: number; hold: Hold; moved: boolean; from: [number, number]; shift: boolean };

/** A press whose drag draws a box: on the empty stock, or on what the drag does not move. */
export type EmptyPress = { kind: "empty"; x: number; y: number; add: boolean; moved: boolean; from: [number, number] };

/** The press on the shape `region` or the part `part`, at `x`, `y` of the screen and `from` of the picture; null where it is on
 * neither. */
export function shapePress(
  design: Design,
  { region, part, add, shift, selection, parts, x, y, from }: { region: number | null; part: number | null; add: boolean; shift: boolean; selection: number[]; parts: number[]; x: number; y: number; from: [number, number] },
): ShapePress | null {
  const pressed = pressedOn(design, region, part);
  return pressed && { kind: "shape", x, y, hold: pressHold(pressed, add, selection, parts), moved: false, from, shift };
}

/** The press has become a drag: "selection" where the mode that is on drags it (`drags`: it has such a drag), else the press it
 * goes on as, which draws a box. A press with Shift adds or takes away, and never moves: Shift is a step once the drag has begun. */
export function shapeDragBegins({ hold, x, y, from, shift }: ShapePress, drags: boolean): "selection" | EmptyPress {
  return pressDrags(hold, drags && !shift) === "selection" ? "selection" : { kind: "empty", x, y, add: hold.add, moved: true, from };
}

/** What to say of dragging what is selected: with Move on it is dragged, else its key turns Move on. */
export const howToDrag = (moving: boolean, it = "it"): string => (moving ? `Drag ${it} to move ${it}` : `Press M to drag ${it}`);
