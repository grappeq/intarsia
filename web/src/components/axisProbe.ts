// What the core is asked for the line it refuses a step on the axis with while a value is missing: one step of this stock with only
// the value in question left out, as it says one such line at a time. Free of the window.

import type { Project } from "../core/types";
import { DEFAULT_SETUP, newStep } from "../state/model";

export type MissingValue = "axisBelowTop" | "holder" | "inChuck";

/** Stand-ins for what is missing besides the value asked about: any the core takes, as it reads none of them here. */
const AXIS_STAND_IN = 100;
const HOLDER_STAND_IN = 20;
const BACK_STAND_IN = -20;
const COLLET_STAND_IN = 10;
const HOUSING_STAND_IN = 50;
const STEP_ID = "axis-line";

/** The project the core is asked about, or null where the stock is on the bed or the value is there. */
export function lineProbe(project: Project, missing: MissingValue): { project: Project; stepId: string } | null {
  const { base, machine } = project;
  if (base.held !== "axis") return null;
  const lacks = {
    axisBelowTop: machine.axis?.axisBelowTop === undefined,
    holder: machine.holderDiameter === undefined,
    inChuck: base.inChuck === undefined,
  };
  if (!lacks[missing]) return null;
  const step = { ...newStep("pocket", [], [], DEFAULT_SETUP), id: STEP_ID };
  const axis = missing === "axisBelowTop" ? machine.axis : { ...machine.axis, axisBelowTop: machine.axis?.axisBelowTop ?? AXIS_STAND_IN, backY: machine.axis?.backY ?? BACK_STAND_IN };
  const holderDiameter = missing === "inChuck" ? (machine.holderDiameter ?? HOLDER_STAND_IN) : machine.holderDiameter;
  const design = project.design && { ...project.design, regions: [], layers: undefined, models: undefined };
  // What else stands over the bit has no field's line here: stood in for where it is missing.
  const over = { holderDiameter, holderHeight: machine.holderHeight ?? COLLET_STAND_IN, spindleDiameter: machine.spindleDiameter ?? HOUSING_STAND_IN };
  return { project: { ...project, design, steps: [step], tools: [], machine: { ...machine, ...over, axis } }, stepId: STEP_ID };
}
