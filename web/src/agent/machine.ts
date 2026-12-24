// The machine's settings that a bar on the 4th axis hangs on, as an agent reads and sets them: the module's sizes and the holder's
// diameter, and what the module has at its far end. They are the user's own, kept for every project, so the page asks the user before they are changed.

import { SIZE_ROWS } from "../components/axisSettingsRows";
import type { FarEnd, Machine, MachineAxis } from "../core/types";
import { axisKept } from "../state/axis";
import { FAR_ENDS, farEndOf, withFarEnd } from "../state/axisFarEnd";
import { axisDefault, axisSizeRefusal, withAxisSize, type AxisSize } from "../state/machineAxis";
import { MACHINE_HOLDING, withMachineChange } from "../state/model";
import type { Command } from "./commands";
import { object, type Schema } from "./schema";

/** The module's sizes, each with its words on the page. */
const SIZES: Record<AxisSize, string> = {
  jawsFace: "Jaws' face from X0, mm.",
  chuckDiameter: "The circle the chuck sweeps as it turns with its jaws set on the bar, mm across. The default 50 is the chuck's body alone, not measured.",
  tailstockDiameter: "Tailstock's body, mm across.",
  farChuckDiameter: "The circle a second chuck sweeps with its jaws set on the bar, mm across. Not typed: taken as the first chuck's, not measured.",
  longestBar: "The longest bar the module takes, mm.",
  widestBar: "The widest circle a bar may sweep as it turns with no warning, mm across. A wider bar is built, with a warning.",
  clearance: "How much a tool keeps off the chucks and the tailstock, mm.",
  aSign: "1 or -1: which way A turns. At A90, 1 brings the back face up.",
  turnRate: "A turns at, degrees a minute.",
  axisBelowTop:
    "How far the axis lies below the flat bottom of the nut that grips the tool, where the tool comes out, with Z fully up, mm. It has no default: no step is cut on the axis until it is typed.",
};

const FAR_END = 'What the module has at the bar\'s far end: "tailstock" (the default), "chuck" (a second chuck) or "none".';

/** The sizes with no row in the settings yet, by the short name the page's question gives them; `unit` empty where it has none. */
const UNSHOWN: Partial<Record<AxisSize, { label: string; unit: string }>> = {
  farChuckDiameter: { label: "Second chuck and jaws sweep", unit: "mm across" },
  longestBar: { label: "Longest bar", unit: "mm" },
  widestBar: { label: "Widest bar with no warning", unit: "mm across" },
  clearance: { label: "Kept off the chucks and the tailstock", unit: "mm" },
  aSign: { label: "Which way A turns", unit: "" },
};

/** A size's name in the page's question: its row's in the settings, where there is one. */
function shortName(size: AxisSize): string {
  const { label, unit } = SIZE_ROWS.find((row) => row.size === size) ?? UNSHOWN[size]!;
  return unit ? `${label} (${unit})` : label;
}

const FAR_END_NAMES: Record<FarEnd, string> = { tailstock: "tailstock", chuck: "second chuck", none: "nothing" };

/** The sizes as an agent reads them: the value, and whether it was typed. Not typed: the Carvera Air's default, which is not measured. */
export function sizesSaid(machine: Machine): Record<AxisSize, { value: number | null; typed: boolean }> & { farEnd: { value: FarEnd; typed: boolean } } {
  const typed: MachineAxis = machine.axis ?? {};
  const sizes = Object.fromEntries(
    (Object.keys(SIZES) as AxisSize[]).map((size) => [size, { value: typed[size] ?? axisDefault(typed, size) ?? null, typed: typed[size] !== undefined }]),
  ) as Record<AxisSize, { value: number | null; typed: boolean }>;
  return { ...sizes, farEnd: { value: farEndOf(typed), typed: typed.farEnd !== undefined } };
}

const farEndName = (machine: Machine): string => (machine.axis?.farEnd ? FAR_END_NAMES[machine.axis.farEnd] : "default");

const said = (machine: Machine) => ({ machine: machine.name, holderDiameter: machine.holderDiameter ?? null, axis: sizesSaid(machine) });

/** machine_get and machine_set; `refuse` makes a command's error. */
export function machineCommands(refuse: (code: "invalid_input" | "failed", text: string) => Error): Command[] {
  return [
    {
      name: "machine_get",
      title: "The machine's 4th-axis sizes",
      description:
        "The machine's settings a bar on the 4th axis hangs on, to read: `holderDiameter` (mm, null while not typed; no step is cut on the axis without it) and `axis`, the 4th axis module's sizes and what it has at its far end (farEnd), each { value, typed }. typed false: the default of the Carvera Air's module, which is the Controller's drawing, not measured; farChuckDiameter not typed is the first chuck's, not measured. axisBelowTop has no default: value null until it is typed. They are the user's own settings, kept for every project. machine_set changes them.",
      inputSchema: object({}),
      readOnly: true,
      run: async (_input, host) => said(host.state().machine),
    },
    {
      name: "machine_set",
      title: "Set the machine's 4th-axis sizes",
      description:
        "Sets the holder's diameter, the 4th axis module's sizes and what it has at its far end (farEnd) in the machine's settings: only what is named changes, and null clears a size back to the Carvera Air's default (farChuckDiameter to the first chuck's, axisBelowTop and holderDiameter back to not typed). These are the user's own settings, kept for every project: call it only when the user asks, with numbers the user gave; the page asks them to allow the change. A size out of range, or a longest bar shorter than the open project's bar, is refused and nothing is changed. With dryRun, answers what would change without asking or changing.",
      inputSchema: object({
        holderDiameter: { type: "number", nullable: true, exclusiveMinimum: 0, maximum: MACHINE_HOLDING.holderDiameter.max, description: "The holder's diameter, mm." },
        axis: object({
          ...Object.fromEntries((Object.entries(SIZES) as [AxisSize, string][]).map(([size, description]) => [size, { type: "number", nullable: true, description } as Schema])),
          farEnd: { type: "string", enum: [...FAR_ENDS], nullable: true, description: FAR_END },
        }),
        dryRun: { type: "boolean" },
      }),
      run: async (input, host) => {
        const had = host.state().machine;
        let wanted: Machine = had;
        if (input.holderDiameter !== undefined) wanted = withMachineChange(wanted, { holderDiameter: input.holderDiameter ?? undefined });
        const { farEnd, ...numbers } = (input.axis ?? {}) as Partial<Record<AxisSize, number | null>> & { farEnd?: FarEnd | null };
        if (farEnd !== undefined) {
          const made = withFarEnd(wanted, farEnd ?? undefined);
          if ("refused" in made) throw refuse("invalid_input", made.refused);
          wanted = made.machine;
        }
        for (const [size, value] of Object.entries(numbers) as [AxisSize, number | null][]) {
          const why = value === null ? null : axisSizeRefusal(size, value);
          if (why) throw refuse("invalid_input", why);
          const made = withAxisSize(wanted, size, value ?? undefined);
          if ("refused" in made) throw refuse("invalid_input", made.refused);
          wanted = made.machine;
        }
        if (JSON.stringify(said(had)) === JSON.stringify(said(wanted))) return { unchanged: true, ...said(had) };
        const project = host.state().project;
        const kept = axisKept(project, { ...project, machine: wanted });
        if ("refused" in kept) throw refuse("invalid_input", kept.refused);
        if (input.dryRun) return { dryRun: true, ...said(wanted) };
        const lines = [
          ...(had.holderDiameter !== wanted.holderDiameter ? [`Holder's diameter: ${had.holderDiameter ?? "not typed"} -> ${wanted.holderDiameter ?? "not typed"}`] : []),
          ...(had.axis?.farEnd !== wanted.axis?.farEnd ? [`Far end: ${farEndName(had)} -> ${farEndName(wanted)}`] : []),
          ...(Object.keys(SIZES) as AxisSize[]).filter((s) => had.axis?.[s] !== wanted.axis?.[s]).map((s) => `${shortName(s)}: ${had.axis?.[s] ?? "default"} -> ${wanted.axis?.[s] ?? "default"}`),
        ];
        if (!confirm(`An AI agent asks to change your machine's settings, which every project uses:\n\n${lines.join("\n")}\n\nAllow it?`))
          throw refuse("failed", "The user did not allow the change. Nothing was changed.");
        if (host.state().machine !== had) throw refuse("failed", "Nothing was changed: the machine's settings were changed somewhere else while the user was asked. Read them again with machine_get.");
        const state = await host.apply({ type: "setMachine", machine: wanted });
        return said(state.machine);
      },
    },
  ];
}
