// What the machine's 4th-axis settings show, by what is at the far end and whether a jaw is typed. Free of the window.

import type { Machine, MachineAxis } from "../core/types";
import { farEndOf } from "./axisFarEnd";
import { hasJaws } from "./axisJaws";
import type { AxisSize } from "./machineAxis";

/** The housing's reach from the tool's middle where neither a side nor the width is typed, mm: the core's `HOUSING_LEFT` and `HOUSING_RIGHT`. */
export const HOUSING_SHIPPED = { spindleLeft: 35, spindleRight: 45 } as const;

/** The collet a bar on the axis is held against where none is typed, mm: the core's, measured on one Carvera Air. */
export const COLLET_DEFAULT = { holderDiameter: 16, holderHeight: 20 } as const;

/** What a field of a side of the housing shows where it is not typed: what the core then counts, half of the typed width or the shipped reach. */
export const sideDefault = (machine: Machine, side: keyof typeof HOUSING_SHIPPED): number =>
  machine.spindleDiameter === undefined ? HOUSING_SHIPPED[side] : machine.spindleDiameter / 2;

export interface ScreenShows {
  /** The chucks have jaws, typed or by default: their rows, and no sweep. */
  jaws: boolean;
  tailstockBody: boolean;
  /** The sweeps typed by hand: none with jaws, the second chuck's only where there is one. Each is shown empty until typed. */
  sweeps: AxisSize[];
}

export function screenShows(axis: MachineAxis | undefined): ScreenShows {
  const jaws = hasJaws(axis);
  const far = farEndOf(axis);
  const sweeps: AxisSize[] = jaws ? [] : far === "chuck" ? ["chuckDiameter", "farChuckDiameter"] : ["chuckDiameter"];
  return { jaws, tailstockBody: far === "tailstock", sweeps };
}

/** With the chucks said to have no jaws and a sweep left empty no step is cut: said in one line. Null where there are jaws or every sweep is typed. */
export function sweepsUnsaid(axis: MachineAxis | undefined): string | null {
  const { sweeps } = screenShows(axis);
  if (!sweeps.some((size) => axis?.[size] === undefined)) return null;
  return `No step is cut until the jaws' steps or what ${sweeps.length > 1 ? "each chuck" : "the chuck"} sweeps are typed in the machine's settings.`;
}
