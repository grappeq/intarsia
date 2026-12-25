// What the core is asked for the line it refuses a step on the axis with while a value is missing: one step of this stock with only
// the value in question left out, as it says one such line at a time. Free of the window.

import type { Project } from "../core/types";
import { hasJaws } from "../state/axisJaws";
import { DEFAULT_SETUP, newStep } from "../state/model";

export type MissingValue = "axisBelowTop" | "inChuck" | "sweep" | "farSweep";

/** Stand-ins for what is missing besides the value asked about: any the core takes, as it reads none of them here. */
const AXIS_STAND_IN = 100;
const SWEEP_STAND_IN = 60;
const STEP_ID = "axis-line";

/** The project the core is asked about, or null where the stock is on the bed or the value is there. */
export function lineProbe(project: Project, missing: MissingValue): { project: Project; stepId: string } | null {
  const { base, machine } = project;
  if (base.held !== "axis") return null;
  const lacks = {
    axisBelowTop: machine.axis?.axisBelowTop === undefined,
    inChuck: base.inChuck === undefined,
    sweep: !hasJaws(machine.axis) && machine.axis?.chuckDiameter === undefined,
    farSweep: !hasJaws(machine.axis) && machine.axis?.farEnd === "chuck" && machine.axis?.farChuckDiameter === undefined,
  };
  if (!lacks[missing]) return null;
  const step = { ...newStep("pocket", [], [], DEFAULT_SETUP), id: STEP_ID };
  const sweeps = missing === "sweep" || missing === "farSweep";
  let axis = missing === "axisBelowTop" ? machine.axis : { ...machine.axis, axisBelowTop: machine.axis?.axisBelowTop ?? AXIS_STAND_IN };
  // The first chuck's line is asked with the second's sweep known, and the other way round.
  if (missing === "farSweep") axis = { ...axis, chuckDiameter: axis?.chuckDiameter ?? SWEEP_STAND_IN };
  const design = project.design && { ...project.design, regions: [], layers: undefined, models: undefined };
  // A sweep's line comes after those of how the bar is held: said as held, and in the second chuck where there is one.
  const two = machine.axis?.farEnd === "chuck";
  const held = sweeps ? { ...base, inChuck: 0, ...(two ? { tailstock: true, inFarChuck: 0 } : { tailstock: false, inFarChuck: undefined }) } : base;
  return { project: { ...project, base: held, design, steps: [step], tools: [], machine: { ...machine, axis } }, stepId: STEP_ID };
}
