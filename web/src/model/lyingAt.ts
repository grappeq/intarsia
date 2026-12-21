// The parts of a 3D view of the stock as it lies at a step. A step after a turn is built and its stock shown as the material
// lies then (`StepSide.rotation`, one of the 24 lies), so the part beside it is turned the same way: its holes stand where that side has them. Free of
// the window and of the core, so that it can be tested.

import type { StepSide } from "../core/types";
import { isFirstLie, lieOf, shownLying, type Size } from "./lying";
import type { Shown } from "./shown";

/** The size of the material as it first lay: the drawing as placed on the stock, and the stock's thickness, mm. */
export const sizeOfStock = (design: { width: number; height: number; scale: number }, thickness: number): Size => [design.width * design.scale, design.height * design.scale, thickness];

/**
 * The parts as the material lies at the step `stepId`: the same list where it is the first lie (no turn, a step before the first
 * turn, a step the sides do not name, a rotation that is no lie), else each part turned with the material.
 */
export function partsAtStep(parts: readonly Shown[], sides: readonly StepSide[], stepId: string | null | undefined, size: Size): Shown[] {
  const side = stepId ? sides.find((one) => one.stepId === stepId) : undefined;
  const lie = side ? lieOf(side.rotation) : null;
  return lie && !isFirstLie(lie) ? shownLying(parts, lie, size) : (parts as Shown[]);
}

/** A text for what the lie of a step is, to tell one from another where a view is kept while it stays the same. */
export function lieAt(sides: readonly StepSide[], stepId: string | null | undefined): string {
  const side = stepId ? sides.find((one) => one.stepId === stepId) : undefined;
  return side ? JSON.stringify(side.rotation) : "";
}

