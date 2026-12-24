// What the machine's settings say of each size of the 4th-axis module shown there. Free of the window.

import type { MachineAxis } from "../core/types";
import { axisDefault, axisSizeRefusal, type AxisSize } from "../state/machineAxis";

export type ShownSize = "jawsFace" | "chuckDiameter" | "tailstockDiameter" | "axisBelowTop" | "turnRate";

/** `spot`: where the size is measured, said beside its field. */
export const SIZE_ROWS: { size: ShownSize; label: string; unit: string; spot?: string }[] = [
  { size: "jawsFace", label: "Jaws' face from X0", unit: "mm" },
  { size: "chuckDiameter", label: "Chuck and jaws sweep", unit: "mm across" },
  { size: "tailstockDiameter", label: "Tailstock's body", unit: "mm across" },
  { size: "axisBelowTop", label: "Axis below the tool nut, Z fully up", unit: "mm", spot: "From the flat bottom of the nut that grips the tool, where the tool comes out." },
  { size: "turnRate", label: "A turns at", unit: "° a minute" },
];

/** A size's value and whether it was typed: what was not typed is the Carvera Air's, which nobody has measured. */
export function sizeSaid(axis: MachineAxis | undefined, size: AxisSize): { value: number | undefined; typed: boolean; standard: number | undefined } {
  const standard = axisDefault(axis, size);
  const typed = axis?.[size] !== undefined;
  return { value: axis?.[size] ?? standard, typed, standard };
}

/** Whether a size is marked "not measured": one shown with a default that nobody typed. An empty one has nothing to mark. */
export const notMeasured = (axis: MachineAxis | undefined, size: AxisSize): boolean => {
  const said = sizeSaid(axis, size);
  return !said.typed && said.value !== undefined;
};

/** The refusals' lines by the sizes' fields: each its own. */
export type SizeLines = Partial<Record<AxisSize, string>>;

/** The lines with that of `size` set, or taken away where it is null. */
export function withLine(lines: SizeLines, size: AxisSize, line: string | null): SizeLines {
  const { [size]: _was, ...rest } = lines;
  return line === null ? rest : { ...rest, [size]: line };
}

/**
 * What a field's lines become as it takes what is typed: a text that is no number the size can be, a negative one say, is put back
 * with the size's refusal by the field; a value the field holds already takes its line away. A new one is `withAxisSize`'s to say.
 */
export function linesAfterEntry(lines: SizeLines, size: AxisSize, kind: "unusable" | "kept" | "new"): SizeLines {
  if (kind === "new") return lines;
  return withLine(lines, size, kind === "kept" ? null : axisSizeRefusal(size, -1));
}
