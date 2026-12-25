// The stepped jaws of the chucks on the 4th axis as the page keeps them: the jaw's steps with the machine (`machine.axis.jaws`), and with
// the bar which face of them holds it (`base.heldOn`). The words and the
// ranges are the core's (`axis/jaws.rs`); how the jaws stand on a bar is the core's alone (`jawsOnBar`). Free of the window.

import type { ChuckJaws, HeldOn, Machine, MachineAxis, Project } from "../core/types";

/** The usual way in first, and reversed from the riser nearest the jaw's short end outward. */
export const HELD_ON: readonly HeldOn[] = ["tip", "inner", "outer", "outermost"];

/** How many steps a jaw may have, and how long a size of one may be, mm. */
export const LEAST_STEPS = 2;
export const MOST_STEPS = 4;
const MOST_LENGTH = 1000;

const size = (v: unknown): boolean => typeof v === "number" && Number.isFinite(v) && v > 0 && v <= MOST_LENGTH;

/** Why `value` cannot be a jaw, in one line; null where it can. */
export function jawsRefusal(value: unknown): string | null {
  const { steps, thick } = (value && typeof value === "object" ? value : {}) as { steps?: unknown; thick?: unknown };
  if (!Array.isArray(steps)) return "The chuck's jaws are steps from the long end, each wide and out, and how thick a jaw is across.";
  if (steps.length < LEAST_STEPS || steps.length > MOST_STEPS) return `A jaw has ${LEAST_STEPS} to ${MOST_STEPS} steps.`;
  if (!steps.every((s) => size(s?.wide) && size(s?.out)) || !size(thick)) return `A size of a jaw is more than 0 and at most ${MOST_LENGTH} mm.`;
  if (steps.some((s, i) => i > 0 && s.out >= steps[i - 1].out)) return "A jaw's steps are told from its long end, each standing less far out of the chuck's face than the one before it.";
  return null;
}

/** Whether the chucks have jaws, typed or by default. */
export const hasJaws = (axis: MachineAxis | undefined): boolean => axis?.jaws !== "none";

/** The jaws as they are typed; undefined where they are left out, for the default, and where there are said to be none. */
export const typedJaws = (axis: MachineAxis | undefined): ChuckJaws | undefined => (axis?.jaws === "none" ? undefined : axis?.jaws);

/** The jaw with its own fields alone. */
const plain = (jaws: ChuckJaws): ChuckJaws => ({ steps: jaws.steps.map(({ wide, out }) => ({ wide, out })), thick: jaws.thick });

/** The jaw, or "none", out of anything stored; undefined where it is neither. */
export const readJaws = (stored: unknown): ChuckJaws | "none" | undefined => (stored === "none" ? stored : jawsRefusal(stored) ? undefined : plain(stored as ChuckJaws));

/** The machine with its jaws set, said to be none, or cleared (`undefined`: left out, for the default). What is no jaw is refused. */
export function withJaws(machine: Machine, jaws: ChuckJaws | "none" | undefined): { machine: Machine } | { refused: string } {
  const why = jaws === undefined || jaws === "none" ? null : jawsRefusal(jaws);
  if (why) return { refused: why };
  const { jaws: _had, ...others } = machine.axis ?? {};
  const axis: MachineAxis = jaws === undefined ? others : { ...others, jaws: jaws === "none" ? jaws : plain(jaws) };
  const { axis: _was, ...rest } = machine;
  return { machine: Object.keys(axis).length > 0 ? { ...rest, axis } : rest };
}

/** Why the nearest and the furthest a jaw comes to the axis do not go together, in one line; null where they do. */
export function travelRefusal(axis: MachineAxis | undefined): string | null {
  const { jawsFrom, jawsTo } = axis ?? {};
  return jawsFrom !== undefined && jawsTo !== undefined && jawsFrom > jawsTo ? "The nearest a jaw's inner end comes to the axis is no more than the furthest it does." : null;
}

/** Why the core would not read what the bar says of the jaws, in one line; null where it would. */
export function heldInJawsRefusal({ heldOn }: Project["base"]): string | null {
  if (heldOn !== undefined && !HELD_ON.includes(heldOn)) return 'What of the chuck\'s jaws holds the bar is "tip", "inner", "outer" or "outermost".';
  return null;
}
