// The machine's settings that a bar on the 4th axis hangs on, as an agent reads and sets them: the module's sizes and the holder's
// diameter. They are the user's own, kept for every project, so the page asks the user before they are changed.

import type { Machine, MachineAxis } from "../core/types";
import { axisKept } from "../state/axis";
import { AXIS_DEFAULTS, axisSizeRefusal, withAxisSize, type AxisSize } from "../state/machineAxis";
import { MACHINE_HOLDING, withMachineChange } from "../state/model";
import type { Command } from "./commands";
import { object, type Schema } from "./schema";

/** The module's sizes, each with its words on the page. */
const SIZES: Record<AxisSize, string> = {
  jawsFace: "Jaws' face from X0, mm.",
  chuckDiameter: "Chuck and jaws sweep, mm across.",
  tailstockDiameter: "Tailstock's body, mm across.",
  longestBar: "The longest bar the module takes, mm.",
  widestBar: "The widest bar the module takes, mm across.",
  clearance: "How much a tool keeps off the chuck and the tailstock, mm.",
  aSign: "1 or -1: which way A turns. At A90, 1 brings the back face up.",
  turnRate: "A turns at, degrees a minute.",
  axisBelowTop: "Axis below the top of Z, mm. It has no default: no step is cut on the axis until it is typed.",
};

/** The sizes as an agent reads them: the value, and whether it was typed. Not typed: the Carvera Air's default, which is not measured. */
export function sizesSaid(machine: Machine): Record<AxisSize, { value: number | null; typed: boolean }> {
  const typed: MachineAxis = machine.axis ?? {};
  return Object.fromEntries(
    (Object.keys(SIZES) as AxisSize[]).map((size) => [size, { value: typed[size] ?? (size === "axisBelowTop" ? null : AXIS_DEFAULTS[size]), typed: typed[size] !== undefined }]),
  ) as Record<AxisSize, { value: number | null; typed: boolean }>;
}

const said = (machine: Machine) => ({ machine: machine.name, holderDiameter: machine.holderDiameter ?? null, axis: sizesSaid(machine) });

/** machine_get and machine_set; `refuse` makes a command's error. */
export function machineCommands(refuse: (code: "invalid_input" | "failed", text: string) => Error): Command[] {
  return [
    {
      name: "machine_get",
      title: "The machine's 4th-axis sizes",
      description:
        "The machine's settings a bar on the 4th axis hangs on, to read: `holderDiameter` (mm, null while not typed; no step is cut on the axis without it) and `axis`, the 4th axis module's sizes, each { value, typed }. typed false: the default of the Carvera Air's module, which is the Controller's drawing, not measured. axisBelowTop has no default: value null until it is typed. They are the user's own settings, kept for every project. machine_set changes them.",
      inputSchema: object({}),
      readOnly: true,
      run: async (_input, host) => said(host.state().machine),
    },
    {
      name: "machine_set",
      title: "Set the machine's 4th-axis sizes",
      description:
        "Sets the holder's diameter and the 4th axis module's sizes in the machine's settings, as Settings, Machine does: only what is named changes, and null clears a size back to the Carvera Air's default (axisBelowTop and holderDiameter back to not typed). These are the user's own settings, kept for every project: call it only when the user asks, with numbers the user gave; the page asks them to allow the change. A size out of range, or a longest or widest bar smaller than the open project's bar, is refused and nothing is changed. With dryRun, answers what would change without asking or changing.",
      inputSchema: object({
        holderDiameter: { type: "number", nullable: true, exclusiveMinimum: 0, maximum: MACHINE_HOLDING.holderDiameter.max, description: "The holder's diameter, mm." },
        axis: object(Object.fromEntries((Object.entries(SIZES) as [AxisSize, string][]).map(([size, description]) => [size, { type: "number", nullable: true, description } as Schema]))),
        dryRun: { type: "boolean" },
      }),
      run: async (input, host) => {
        const had = host.state().machine;
        let wanted: Machine = had;
        if (input.holderDiameter !== undefined) wanted = withMachineChange(wanted, { holderDiameter: input.holderDiameter ?? undefined });
        for (const [size, value] of Object.entries((input.axis ?? {}) as Record<AxisSize, number | null>) as [AxisSize, number | null][]) {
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
          ...(Object.keys(SIZES) as AxisSize[]).filter((s) => had.axis?.[s] !== wanted.axis?.[s]).map((s) => `${SIZES[s]} ${had.axis?.[s] ?? "default"} -> ${wanted.axis?.[s] ?? "default"}`),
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
