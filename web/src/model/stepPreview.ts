// What the view of one step's file is told of how the material lies. Free of the window and of the core.

import type { Project, StepSide } from "../core/types";
import { lieShownKey } from "./boardLying";

/**
 * The `lie` of the 3D view of a step's file (`lieShownKey` of the step's side): on the 4th axis, where the core's block of the step is
 * the bar as it lies there, so that the view knows a slant from a quarter angle. Empty on the bed, as before.
 */
export const stepPreviewLie = (project: Project, side: StepSide | undefined): string => (project.base.held === "axis" ? lieShownKey(side?.rotation) : "");
