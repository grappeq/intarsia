// What holds the bar's far end on the 4th axis: the machine says what its module has there (`machine.axis.farEnd`: a tailstock, a second
// chuck like the first, or nothing), and the bar says whether its far end is on it (`base.tailstock`) and, of a second chuck, how much
// of it those jaws hold (`base.inFarChuck`). The words and the checks are the core's (`axis/far_end.rs`). Free of the window.

import type { FarEnd, Machine, MachineAxis, Project } from "../core/types";
import { fmt } from "./model";

export const FAR_ENDS: readonly FarEnd[] = ["tailstock", "chuck", "none"];

/** What the core reads a `farEnd` left out as. */
export const DEFAULT_FAR_END: FarEnd = "tailstock";

export const farEndOf = (axis: MachineAxis | undefined): FarEnd => axis?.farEnd ?? DEFAULT_FAR_END;

/** Why `value` cannot be what is at the far end, in one line; null where it can. */
export function farEndRefusal(value: unknown): string | null {
  return FAR_ENDS.includes(value as FarEnd) ? null : 'What is at the far end of the 4th axis is "tailstock", "chuck" or "none".';
}

/** The machine with what is at the far end set, or cleared to the default (`undefined`: left out). Another word is refused. */
export function withFarEnd(machine: Machine, value: FarEnd | undefined): { machine: Machine } | { refused: string } {
  if (value !== undefined) {
    const why = farEndRefusal(value);
    if (why) return { refused: why };
  }
  const axis: MachineAxis = { ...machine.axis, farEnd: value };
  if (value === undefined) delete axis.farEnd;
  const { axis: _was, ...rest } = machine;
  return { machine: Object.keys(axis).length > 0 ? { ...rest, axis } : rest };
}

/**
 * Why the core would not read a bar `long` mm long (null with no drawing) for how much of it is in the second chuck, in one line. Only
 * a bar held in a second chuck of the machine is held to its length: with the far end free, or where the machine `has` no second chuck,
 * the core reads the project and refuses its steps.
 */
export function inFarChuckRefusal(base: Project["base"], long: number | null, has: FarEnd): string | null {
  const far = base.inFarChuck;
  if (far === undefined) return null;
  if (!(Number.isFinite(far) && far >= 0)) return "How much of the bar is in the second chuck must be 0 mm or more.";
  const near = base.inChuck ?? 0;
  if (long === null || !base.tailstock || has !== "chuck" || near + far <= long - 0.001) return null;
  return `${fmt(near)} mm of the bar are in the chuck and ${fmt(far)} mm in the second chuck, and the bar is ${fmt(long)} mm long: nothing of it is left between them to be cut.`;
}

/** The words of the row that says what the bar's far end is on: its name, and the choice that it is held. */
export function farEndChoice(farEnd: FarEnd): { label: string; held: string } {
  if (farEnd === "chuck") return { label: "Far end", held: "In the second chuck" };
  return { label: "Free end", held: farEnd === "tailstock" ? "On the tailstock" : "Held" };
}
