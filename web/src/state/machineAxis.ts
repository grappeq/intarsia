// The sizes of the machine's 4th-axis module as the page keeps them with the machine: read from what is stored, and set one by one.
// The ranges and the Carvera Air's defaults are the core's (`axis/module.rs`), held against it by `axis.test.ts`. Free of the window,
// and of the model, which reads the machine with it.

import type { ChuckJaws, Machine, MachineAxis } from "../core/types";
import { farEndRefusal } from "./axisFarEnd";
import { readJaws, travelRefusal } from "./axisJaws";

/** The module's sizes, which are numbers. What is at its far end is a word, and is `axisFarEnd.ts`'s; the jaws' steps are `axisJaws.ts`'s. */
export type AxisSize = Exclude<keyof MachineAxis, "farEnd" | "jaws">;

/** The defaults the core reads a size left out as. `axisBelowTop`, `jawsFrom` and `jawsTo` have none, and `farChuckDiameter` follows the first chuck's. */
export const AXIS_DEFAULTS = {
  jawsFace: 39.4,
  chuckDiameter: 50,
  tailstockDiameter: 47,
  longestBar: 200,
  widestBar: 92,
  clearance: 2,
  aSign: 1,
  turnRate: 1800,
  backY: -21,
} as const;

/** The jaws the core reads where the machine says nothing of them. */
export const JAWS_DEFAULT: ChuckJaws = { steps: [{ wide: 9.2, out: 13.4 }, { wide: 8.4, out: 8.5 }, { wide: 8.9, out: 3.3 }], thick: 10 };

/** The jaws the settings show: the typed ones, else the default's; undefined where the chucks are said to have none. */
export const shownJaws = (axis: MachineAxis | undefined): ChuckJaws | undefined => (axis?.jaws === "none" ? undefined : (axis?.jaws ?? JAWS_DEFAULT));

/** The project format version whose defaults the sizes left out are read as, written beside the stored machine (`storedMachine`). */
export const DEFAULTS_VERSION = 29;

/**
 * The stored axis of a machine written before the measured defaults, holding the numbers it was read by: the core's rule for a
 * project file of version 28 (`axis/before_defaults.rs`), held against it by `storedMachine.test.ts`. Only an axis that says how far
 * its chuck reaches (`jaws` or a sweep) cut anything; any other is left as it is and takes the defaults.
 */
export function beforeDefaults(axis: unknown): unknown {
  if (!axis || typeof axis !== "object") return axis;
  const out: Record<string, unknown> = { ...(axis as Record<string, unknown>) };
  const says = (key: string) => out[key] !== undefined && out[key] !== null;
  if (!["jaws", "chuckDiameter", "farChuckDiameter"].some(says)) return axis;
  for (const [key, was] of [["jaws", "none"], ["jawsFace", 44], ["tailstockDiameter", 70]] as const) if (!says(key)) out[key] = was;
  return out;
}

/** The most a length of the module may be, mm, and the most A may be said to turn at, degrees a minute. */
export const MOST_LENGTH = 1000;
export const MOST_TURN_RATE = 100_000;

/** What the core reads a size left out as; undefined where it has no default. A second chuck's sweep is the first's as that is read. */
export function axisDefault(axis: MachineAxis | undefined, size: AxisSize): number | undefined {
  if (size === "axisBelowTop" || size === "jawsFrom" || size === "jawsTo") return undefined;
  if (size === "farChuckDiameter") return axis?.chuckDiameter ?? AXIS_DEFAULTS.chuckDiameter;
  return AXIS_DEFAULTS[size];
}

const SIZES: readonly AxisSize[] = ["jawsFace", "chuckDiameter", "tailstockDiameter", "farChuckDiameter", "jawsFrom", "jawsTo", "longestBar", "widestBar", "clearance", "aSign", "turnRate", "axisBelowTop", "backY"];

/** Why a size cannot be `value`, in one line; null where it can. */
export function axisSizeRefusal(size: AxisSize, value: unknown): string | null {
  if (size === "aSign") return value === 1 || value === -1 ? null : "The sign of A is 1 or -1.";
  // A Y of the machine, which counts from its corner at the back: none is over 0.
  if (size === "backY") return typeof value === "number" && value >= -MOST_LENGTH && value <= 0 ? null : `Where the back is, the machine's own Y, is from -${MOST_LENGTH} to 0 mm.`;
  // The jaws may close on the axis itself.
  if (size === "jawsFrom" && value === 0) return null;
  const most = size === "turnRate" ? MOST_TURN_RATE : MOST_LENGTH;
  if (typeof value === "number" && Number.isFinite(value) && value > 0 && value <= most) return null;
  return size === "turnRate" ? `A turns at more than 0 and at most ${most} degrees a minute.` : `A size of the 4th axis is more than 0 and at most ${most} mm.`;
}

/** The module's sizes out of anything stored: those the core would take, and undefined where there is none. */
export function readAxis(stored: unknown): MachineAxis | undefined {
  if (!stored || typeof stored !== "object") return undefined;
  const from = stored as Record<string, unknown>;
  const out: Record<string, unknown> = {};
  for (const size of SIZES) if (from[size] !== undefined && from[size] !== null && !axisSizeRefusal(size, from[size])) out[size] = from[size];
  if (travelRefusal(out)) delete out.jawsFrom, delete out.jawsTo;
  const jaws = readJaws(from.jaws);
  if (jaws) out.jaws = jaws;
  if (!farEndRefusal(from.farEnd)) out.farEnd = from.farEnd;
  return Object.keys(out).length > 0 ? (out as MachineAxis) : undefined;
}

/**
 * The machine with a size of the module set, or cleared back to the default (`undefined`: left out). A value out of range is refused.
 * Dispatch the machine with `setMachine`; a longest bar shorter than the open project's is refused there.
 */
export function withAxisSize(machine: Machine, size: AxisSize, value: number | undefined): { machine: Machine } | { refused: string } {
  if (value !== undefined) {
    const why = axisSizeRefusal(size, value);
    if (why) return { refused: why };
  }
  const axis: Record<string, unknown> = { ...machine.axis, [size]: value };
  if (value === undefined) delete axis[size];
  const { axis: _was, ...rest } = machine;
  return { machine: Object.keys(axis).length > 0 ? { ...rest, axis: axis as MachineAxis } : rest };
}
