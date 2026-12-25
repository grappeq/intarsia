// "Remove the jaws" and "Put back the jaws' steps" of the machine's settings. What was there is kept while the settings are open:
// the jaw, and the sweeps of each of the two states, so that a sweep shows only where it has a field. Free of the window.

import type { ChuckJaws, Machine } from "../core/types";
import { typedJaws, withJaws } from "./axisJaws";
import { withAxisSize } from "./machineAxis";

const SWEEPS = ["chuckDiameter", "farChuckDiameter"] as const;
type Sweeps = Partial<Record<(typeof SWEEPS)[number], number>>;

export interface JawsMemory {
  /** The typed jaw as it was removed; undefined for the default. */
  jaws?: ChuckJaws;
  /** The sweeps stored beside the jaws when they were removed. */
  withJaws?: Sweeps;
  /** The sweeps as they were when the jaws were put back. */
  without?: Sweeps;
}

const sweepsOf = (machine: Machine): Sweeps => Object.fromEntries(SWEEPS.flatMap((size) => (machine.axis?.[size] === undefined ? [] : [[size, machine.axis[size]]])));

/** The machine with these sweeps and no other. */
function withSweeps(machine: Machine, sweeps: Sweeps): Machine {
  return SWEEPS.reduce((had, size) => {
    const made = withAxisSize(had, size, sweeps[size]);
    return "refused" in made ? had : made.machine;
  }, machine);
}

const jawsSet = (machine: Machine, jaws: ChuckJaws | "none" | undefined): Machine => {
  const made = withJaws(machine, jaws);
  return "refused" in made ? machine : made.machine;
};

export function removeJaws(machine: Machine, memory: JawsMemory): { machine: Machine; memory: JawsMemory } {
  const had = sweepsOf(machine);
  return { machine: withSweeps(jawsSet(machine, "none"), { ...had, ...memory.without }), memory: { ...memory, jaws: typedJaws(machine.axis), withJaws: had } };
}

/** With nothing kept, as after a reload, the default jaw and no sweep. */
export function putBackJaws(machine: Machine, memory: JawsMemory): { machine: Machine; memory: JawsMemory } {
  return { machine: withSweeps(jawsSet(machine, memory.jaws), memory.withJaws ?? {}), memory: { ...memory, without: sweepsOf(machine) } };
}
