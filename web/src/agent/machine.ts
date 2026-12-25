// The machine's settings that a bar on the 4th axis hangs on, as an agent reads and sets them: the module's sizes and what stands over the
// bit (the collet and the spindle's housing), and what the module has at its far end. They are the user's own, kept for every project, so the page asks the user before they are changed.

import { SIZE_ROWS } from "../components/axisSettingsRows";
import type { ChuckJaws, FarEnd, Machine, MachineAxis } from "../core/types";
import { axisKept } from "../state/axis";
import { FAR_ENDS, farEndOf, withFarEnd } from "../state/axisFarEnd";
import { jawsRefusal, MOST_STEPS, withJaws } from "../state/axisJaws";
import { axisDefault, axisSizeRefusal, JAWS_DEFAULT, withAxisSize, type AxisSize } from "../state/machineAxis";
import { MACHINE_HOLDING, MOST_HOUSING_SIDE, withMachineChange } from "../state/model";
import type { Command } from "./commands";
import { object, type Schema } from "./schema";

/** The module's sizes, each with its words on the page. */
const SIZES: Record<AxisSize, string> = {
  jawsFace: "Jaws' tips from X0, mm. Not typed: 39.4, as measured on one Carvera Air.",
  chuckDiameter: "The circle the chuck sweeps as it turns with its jaws set on the bar, mm across. The default 50 is the chuck's body alone, not measured: with jaws \"none\" no step is cut on the axis until it is typed. With jaws it is the chuck's body behind them.",
  tailstockDiameter: "Tailstock's body, mm across. Not typed: 47, as measured on one Carvera Air.",
  farChuckDiameter: "The circle a second chuck sweeps with its jaws set on the bar, mm across. Not typed: taken as the first chuck's, not measured, and with jaws \"none\" no step is cut in a second chuck until this is typed.",
  jawsFrom: "The nearest a jaw's inner end comes to the axis, whichever way in it is, mm, 0 allowed. With jawsTo it says what each face can hold: a bar outside that is warned of. No default.",
  jawsTo: "The furthest a jaw's inner end comes from the axis, mm. No default.",
  longestBar: "The longest bar the module takes, mm.",
  widestBar: "The widest circle a bar may sweep as it turns with no warning, mm across. A wider bar is built, with a warning.",
  clearance: "How much a tool keeps off the chucks and the tailstock, mm.",
  aSign: "1 or -1: which way A turns. At A90, 1 brings the back face up.",
  turnRate: "A turns at, degrees a minute.",
  axisBelowTop:
    "How far the axis lies below the flat bottom of the collet, where the tool comes out, with Z fully up, mm. It has no default: no step is cut on the axis until it is typed.",
  backY:
    "Where the back is: the machine's own Y behind the 4th axis module, mm, from -1000 to 0, as the Controller shows it. A file takes the tool there before each change of tool and at its end. Not typed: -21, as measured on one Carvera Air.",
};

const JAWS =
  "The chucks' jaws, alike on both, as a staircase told from the jaw's long end, the end that stands furthest out of the chuck's face: steps, two to four, each `wide` (along the jaw, towards the axis as it is mounted) and `out` (how far it stands out of the chuck's face, less for each step than for the one before), and `thick` (across), all mm. Not typed: the jaws measured on one Carvera Air (machine_get gives them). \"none\": the chucks have no such jaws, and what each sweeps is then to be typed (chuckDiameter, farChuckDiameter). With jaws, typed or not, the spindle's housing is kept above the jaws step by step, and project_get's holding.jaws.readings says what a caliper should read across them on a bar, for the person to compare (stock_set heldOn says which face holds it).";

const FAR_END = 'What the module has at the bar\'s far end: "tailstock" (the default), "chuck" (a second chuck) or "none".';

/** The sizes `SIZE_ROWS` has no row for, by the short name the page's question gives them; `unit` empty where it has none. */
const UNSHOWN: Partial<Record<AxisSize, { label: string; unit: string }>> = {
  farChuckDiameter: { label: "Second chuck and jaws sweep", unit: "mm across" },
  jawsFrom: { label: "Jaws' inner end from the axis, nearest", unit: "mm" },
  jawsTo: { label: "Jaws' inner end from the axis, furthest", unit: "mm" },
  longestBar: { label: "Longest bar", unit: "mm" },
  widestBar: { label: "Widest bar with no warning", unit: "mm across" },
  clearance: { label: "Kept off the chucks and the tailstock", unit: "mm" },
  aSign: { label: "Which way A turns", unit: "" },
  backY: { label: "Where the back is", unit: "machine Y, mm" },
};

/** What the page's question says of a size that is not typed: the word "default" only where there is one. */
const untyped = (size: AxisSize): string => (axisDefault(undefined, size) === undefined ? "not typed" : "default");

/** A size's name in the page's question: its row's in the settings, where there is one. */
function shortName(size: AxisSize): string {
  const { label, unit } = SIZE_ROWS.find((row) => row.size === size) ?? UNSHOWN[size]!;
  return unit ? `${label} (${unit})` : label;
}

const FAR_END_NAMES: Record<FarEnd, string> = { tailstock: "tailstock", chuck: "second chuck", none: "nothing" };

/** What stands over the bit, the machine's own and not the module's: each with its name in the page's question. */
const OVER = {
  holderDiameter: { name: "Collet width", description: "The collet's width, mm, where the tool comes out. Not typed: 16 on the 4th axis, as measured on one Carvera Air; on the bed it is then not known." },
  holderHeight: { name: "Collet height", description: "How far the collet's flat bottom stands below the underside of the spindle's housing, mm. Not typed: 20 on the 4th axis, as measured on one Carvera Air; on the bed it is then not known." },
  spindleDiameter: {
    name: "Housing width",
    description: "How wide the spindle's housing is, mm: twice the furthest its underside reaches sideways from the tool's middle. It is kept only with holderHeight.",
  },
  spindleLeft: {
    name: "Housing to the left",
    description:
      "How far the spindle's housing reaches to the left of the tool's middle, seen from the front of the machine, mm: towards the first chuck. Used on the 4th axis alone. Not typed: half of spindleDiameter, and where that is not typed either 35, the Carvera Air's as measured on one machine.",
  },
  spindleRight: {
    name: "Housing to the right",
    description:
      "How far the spindle's housing reaches to the right of the tool's middle, seen from the front of the machine, mm: towards the bar's far end. Used on the 4th axis alone. Not typed: half of spindleDiameter, and where that is not typed either 45, the Carvera Air's as measured on one machine.",
  },
} as const;
type Over = keyof typeof OVER;
const OVER_KEYS = Object.keys(OVER) as Over[];
const mostOver = (key: Over): number => (key === "spindleLeft" || key === "spindleRight" ? MOST_HOUSING_SIDE : MACHINE_HOLDING[key].max);

/** The sizes as an agent reads them: the value, and whether it was typed. Not typed: the Carvera Air's default. Jaws said to be none are "none", typed. */
export function sizesSaid(
  machine: Machine,
): Record<AxisSize, { value: number | null; typed: boolean }> & { farEnd: { value: FarEnd; typed: boolean }; jaws: { value: ChuckJaws | "none"; typed: boolean } } {
  const typed: MachineAxis = machine.axis ?? {};
  const sizes = Object.fromEntries(
    (Object.keys(SIZES) as AxisSize[]).map((size) => [size, { value: typed[size] ?? axisDefault(typed, size) ?? null, typed: typed[size] !== undefined }]),
  ) as Record<AxisSize, { value: number | null; typed: boolean }>;
  return { ...sizes, farEnd: { value: farEndOf(typed), typed: typed.farEnd !== undefined }, jaws: { value: typed.jaws ?? JAWS_DEFAULT, typed: typed.jaws !== undefined } };
}

const farEndName = (machine: Machine): string => (machine.axis?.farEnd ? FAR_END_NAMES[machine.axis.farEnd] : "default");

/** The jaws in the page's question: each step's width by how far out it stands, from the long end. */
const jawsSaid = (jaws: ChuckJaws | "none" | undefined): string => (jaws === "none" ? jaws : jaws ? `${jaws.steps.map((s) => `${s.wide} × ${s.out}`).join(", ")}; ${jaws.thick} thick` : "default");

const said = (machine: Machine) => ({
  machine: machine.name,
  holderDiameter: machine.holderDiameter ?? null,
  holderHeight: machine.holderHeight ?? null,
  spindleDiameter: machine.spindleDiameter ?? null,
  spindleLeft: machine.spindleLeft ?? null,
  spindleRight: machine.spindleRight ?? null,
  axis: sizesSaid(machine),
});

/** machine_get and machine_set; `refuse` makes a command's error. */
export function machineCommands(refuse: (code: "invalid_input" | "failed", text: string) => Error): Command[] {
  return [
    {
      name: "machine_get",
      title: "The machine's 4th-axis sizes",
      description:
        "The machine's settings a bar on the 4th axis hangs on, to read: what stands over the bit, `holderDiameter` (the collet's width), `holderHeight` (how far the collet's flat bottom stands below the underside of the spindle's housing), `spindleDiameter` (the housing's width) and `spindleLeft` and `spindleRight` (how far the housing reaches from the tool's middle to the left, towards the first chuck, and to the right, towards the far end, seen from the front), each mm and null while not typed, and `axis`, the 4th axis module's sizes and what it has at its far end (farEnd) and the steps of its chucks' jaws (jaws), each { value, typed }. typed false: the Carvera Air's default. Those of jawsFace, tailstockDiameter, jaws and backY (where the back is), and on the 4th axis a collet 16 wide and 20 high where holderDiameter and holderHeight are null, were measured on one Carvera Air; the others are the Controller's drawing, not measured. farChuckDiameter not typed is the first chuck's, not measured. axisBelowTop, jawsFrom and jawsTo have no default: value null until typed. No step is cut on the axis while axisBelowTop is not typed, or while jaws is \"none\" and chuckDiameter (or farChuckDiameter, in a second chuck) is not typed. A side of the housing not typed is half of spindleDiameter, and where that is not typed either the Carvera Air's, 35 to the left and 45 to the right, as measured on one machine. They are the user's own settings, kept for every project. machine_set changes them.",
      inputSchema: object({}),
      readOnly: true,
      run: async (_input, host) => said(host.state().machine),
    },
    {
      name: "machine_set",
      title: "Set the machine's 4th-axis sizes",
      description:
        "Sets what stands over the bit (holderDiameter, holderHeight, spindleDiameter, spindleLeft, spindleRight), the 4th axis module's sizes, its chucks' jaws (jaws, all of a jaw at once, or \"none\" for chucks without) and what it has at its far end (farEnd) in the machine's settings: only what is named changes, and null clears a size back to the Carvera Air's default (farChuckDiameter to the first chuck's) or, of holderDiameter, holderHeight, spindleDiameter, axisBelowTop, jawsFrom and jawsTo, back to not typed. spindleLeft and spindleRight cleared are half of spindleDiameter, or the Carvera Air's housing where that is not typed. Clearing holderHeight clears spindleDiameter too, and spindleDiameter is refused while there is no holderHeight. These are the user's own settings, kept for every project: call it only when the user asks, with numbers the user gave; the page asks them to allow the change. A size out of range, or a longest bar shorter than the open project's bar, is refused and nothing is changed. With dryRun, answers what would change without asking or changing.",
      inputSchema: object({
        ...Object.fromEntries(
          OVER_KEYS.map((key) => [key, { type: "number", nullable: true, exclusiveMinimum: 0, maximum: mostOver(key), description: OVER[key].description } as Schema]),
        ),
        axis: object({
          ...Object.fromEntries((Object.entries(SIZES) as [AxisSize, string][]).map(([size, description]) => [size, { type: "number", nullable: true, description } as Schema])),
          jaws: {
            anyOf: [
              object(
                {
                  steps: {
                    type: "array",
                    minItems: 2,
                    maxItems: MOST_STEPS,
                    items: object({ wide: { type: "number", exclusiveMinimum: 0 }, out: { type: "number", exclusiveMinimum: 0 } }, ["wide", "out"]),
                  },
                  thick: { type: "number", exclusiveMinimum: 0 },
                },
                ["steps", "thick"],
              ),
              { type: "string", enum: ["none"] },
            ],
            nullable: true,
            description: JAWS,
          },
          farEnd: { type: "string", enum: [...FAR_ENDS], nullable: true, description: FAR_END },
        }),
        dryRun: { type: "boolean" },
      }),
      run: async (input, host) => {
        const had = host.state().machine;
        let wanted: Machine = had;
        const over = Object.fromEntries(OVER_KEYS.filter((key) => input[key] !== undefined).map((key) => [key, input[key] ?? undefined])) as Partial<Machine>;
        const height = "holderHeight" in over ? over.holderHeight : had.holderHeight;
        if (over.spindleDiameter !== undefined && height === undefined)
          throw refuse("invalid_input", "The housing's width is kept only with the collet's height: give holderHeight too. Nothing was changed.");
        if (Object.keys(over).length > 0) wanted = withMachineChange(wanted, over);
        const { farEnd, jaws, ...numbers } = (input.axis ?? {}) as Partial<Record<AxisSize, number | null>> & { farEnd?: FarEnd | null; jaws?: ChuckJaws | "none" | null };
        if (jaws !== undefined) {
          const why = jaws === null || jaws === "none" ? null : jawsRefusal(jaws);
          const made = why ? { refused: why } : withJaws(wanted, jaws ?? undefined);
          if ("refused" in made) throw refuse("invalid_input", made.refused);
          wanted = made.machine;
        }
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
          ...OVER_KEYS.filter((key) => had[key] !== wanted[key]).map((key) => `${OVER[key].name} (mm): ${had[key] ?? "not typed"} -> ${wanted[key] ?? "not typed"}`),
          ...(had.axis?.farEnd !== wanted.axis?.farEnd ? [`Far end: ${farEndName(had)} -> ${farEndName(wanted)}`] : []),
          ...(jawsSaid(had.axis?.jaws) !== jawsSaid(wanted.axis?.jaws) ? [`Chuck jaws, each step wide × out (mm): ${jawsSaid(had.axis?.jaws)} -> ${jawsSaid(wanted.axis?.jaws)}`] : []),
          ...(Object.keys(SIZES) as AxisSize[]).filter((s) => had.axis?.[s] !== wanted.axis?.[s]).map((s) => `${shortName(s)}: ${had.axis?.[s] ?? untyped(s)} -> ${wanted.axis?.[s] ?? untyped(s)}`),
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
