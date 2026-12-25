// How thick the material stands for the shapes a view shows: what their tops and floors are measured against. At a slant that is the
// bar as it stands there, which only the core says. Free of the window and of the core.

import type { StepSide } from "../core/types";
import type { Rot } from "./lie";
import { thicknessLying } from "./lyingAt";
import { saidOfStep } from "./slant";

/** The size (width, depth, thickness) of the bar at the slant of side `side`, or null where the core has not said it. */
export const slantSizeOfSide = (sides: readonly StepSide[], side: number): [number, number, number] | null =>
  saidOfStep(sides.find((one) => one.side === side && one.face === null)).size;

/**
 * The thickness for a view: at a slant (`angle` set) the bar's as it stands, null where the core has not said it, and else the
 * material's as it lies there (`thicknessLying`). `sides` are those of `sidesNow`.
 */
export const shownThickness = (
  view: { side: number; lie: Rot | null; angle?: number },
  sides: readonly StepSide[],
  design: { width: number; height: number; scale: number } | null | undefined,
  thickness: number,
): number | null => (view.angle === undefined ? thicknessLying(view.lie, design, thickness) : (slantSizeOfSide(sides, view.side)?.[2] ?? null));
