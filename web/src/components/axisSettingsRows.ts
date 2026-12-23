// What the machine's settings say of each size of the 4th-axis module shown there. Free of the window.

import type { MachineAxis } from "../core/types";
import { AXIS_DEFAULTS, MOST_LENGTH, MOST_TURN_RATE } from "../state/machineAxis";

export type ShownSize = "jawsFace" | "chuckDiameter" | "tailstockDiameter" | "axisBelowTop" | "turnRate";

export const SIZE_ROWS: { size: ShownSize; label: string; unit: string; max: number }[] = [
  { size: "jawsFace", label: "Jaws' face from X0", unit: "mm", max: MOST_LENGTH },
  { size: "chuckDiameter", label: "Chuck and jaws sweep", unit: "mm across", max: MOST_LENGTH },
  { size: "tailstockDiameter", label: "Tailstock's body", unit: "mm across", max: MOST_LENGTH },
  { size: "axisBelowTop", label: "Axis below the top of Z", unit: "mm", max: MOST_LENGTH },
  { size: "turnRate", label: "A turns at", unit: "° a minute", max: MOST_TURN_RATE },
];

/** A size's value and whether it was typed: what was not typed is the Carvera Air's, which nobody has measured. */
export function sizeSaid(axis: MachineAxis | undefined, size: keyof MachineAxis): { value: number | undefined; typed: boolean; standard: number | undefined } {
  const standard = size === "axisBelowTop" ? undefined : AXIS_DEFAULTS[size];
  const typed = axis?.[size] !== undefined;
  return { value: axis?.[size] ?? standard, typed, standard };
}

/** Whether a size is marked "not measured": one shown with a default that nobody typed. An empty one has nothing to mark. */
export const notMeasured = (axis: MachineAxis | undefined, size: keyof MachineAxis): boolean => {
  const said = sizeSaid(axis, size);
  return !said.typed && said.value !== undefined;
};
