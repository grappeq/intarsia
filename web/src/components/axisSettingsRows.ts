// What the machine's settings say of each size of the 4th-axis module shown there, and of what stands over the bit. Free of the window.

import type { Machine, MachineAxis } from "../core/types";
import { COLLET_DEFAULT, sideDefault } from "../state/axisScreen";
import { axisDefault, axisSizeRefusal, type AxisSize } from "../state/machineAxis";

export type ShownSize = "jawsFace" | "chuckDiameter" | "tailstockDiameter" | "axisBelowTop" | "turnRate";

/** `spot`: where the size is measured, said beside its field. */
export const SIZE_ROWS: { size: ShownSize; label: string; unit: string; spot?: string }[] = [
  { size: "jawsFace", label: "Jaws' tips from X0", unit: "mm" },
  { size: "chuckDiameter", label: "Chuck and jaws sweep", unit: "mm across" },
  { size: "tailstockDiameter", label: "Tailstock's body", unit: "mm across" },
  { size: "axisBelowTop", label: "Axis below the collet, Z fully up", unit: "mm", spot: "From the flat bottom of the collet, where the tool comes out." },
  { size: "turnRate", label: "A turns at", unit: "° a minute" },
];

/** The mark by a default that was measured on one machine, and by one that is the maker's own. */
export const MEASURED_MARK = "measured on one Carvera Air";
export const MAKER_MARK = "Makera's";

/** A size's value and whether it was typed: what was not typed is its default. */
export function sizeSaid(axis: MachineAxis | undefined, size: AxisSize): { value: number | undefined; typed: boolean; standard: number | undefined } {
  const standard = axisDefault(axis, size);
  const typed = axis?.[size] !== undefined;
  return { value: axis?.[size] ?? standard, typed, standard };
}

/** Where each default comes from; a size not here has no mark (a choice of the app, or a thing with no default). */
const MARKS: Partial<Record<AxisSize, string>> = {
  jawsFace: MEASURED_MARK,
  tailstockDiameter: MEASURED_MARK,
  backY: MEASURED_MARK,
  longestBar: MAKER_MARK,
  widestBar: MAKER_MARK,
  turnRate: MAKER_MARK,
};

/** The mark beside a size that shows its default; null where it was typed or has none to mark. */
export const defaultMark = (axis: MachineAxis | undefined, size: AxisSize): string | null => (sizeSaid(axis, size).typed ? null : (MARKS[size] ?? null));

/** What stands over the bit, shown with its default in its field as the module's sizes are. */
export type OverKey = "holderDiameter" | "holderHeight" | "spindleLeft" | "spindleRight";

export interface OverSaid {
  value: number;
  typed: boolean;
  /** The default, as `Put back` says it. */
  standard: number;
  mark: string | null;
}

export function overSaid(machine: Machine, key: OverKey): OverSaid {
  const side = key === "spindleLeft" || key === "spindleRight";
  const standard = side ? sideDefault(machine, key) : COLLET_DEFAULT[key];
  const typed = machine[key] !== undefined;
  // A side left out with the housing's width typed is half of that, which nobody measured for this side.
  const from = side && machine.spindleDiameter !== undefined ? "half the housing width" : MEASURED_MARK;
  return { value: machine[key] ?? standard, typed, standard, mark: typed ? null : from };
}

/** The one mark of the housing's two sides; null where both are typed. */
export const housingMark = (machine: Machine): string | null => overSaid(machine, "spindleLeft").mark ?? overSaid(machine, "spindleRight").mark;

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
