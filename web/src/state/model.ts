// Pure helpers over the data model: no React, no storage.

import { beforeDefaults, DEFAULTS_VERSION, readAxis } from "./machineAxis";
import { freeName, layersOf } from "./layers";
import { shapesProblem, tieOf, vbitProblem, withShapesChosen, type Chosen } from "../model/tie";
import { withLevels, type Levels } from "../model/levels";
import { withDepthToPart } from "../model/facingDepth";
import type { Rot } from "../model/lie";
import { downToPartProblem, downToPartWords, toModelOf } from "../model/downToPart";
import { THREAD_LIMITS, threadName, threadSummary } from "../model/threads";
import { linesOf, shapesFor } from "./arrange";
import type { ContourOp, CutOverride, FacingOp, CutResult, CuttingSettings, Design, Layer, GlueStep, SawStep, TurnStep, Task, Step, Part, StepType, Machine, Material, MaterialInfo, Profile, Project, Ring, Setup, StepSide, ThreadOp, Tool, ToolKind, ToolLists, TrueInlay } from "../core/types";

import coreValues from "../core/core-values.json";
import { DEFAULT_STOCK_COLOR, newInlayColor, suggestedStockColor } from "./swatches";
import { turnLine } from "./turnLine";

export { DEFAULT_STOCK_COLOR } from "./swatches";

export function newId(): string {
  return crypto.randomUUID();
}

/** Machines whose limits can be filled in with one click. The first is the one a new installation starts with. */
// Defaults and limits come from the core, by way of core-values.json: a test of the core holds that file to what the core says.

/** The machine a new installation starts with: the core's own. */
export const MACHINE_HOLDING = coreValues.machine.holding;
/** The most the housing may reach to one side of the tool's middle, mm: half of the widest it may be, as the core has it. */
export const MOST_HOUSING_SIDE = MACHINE_HOLDING.spindleDiameter.max / 2;
export const DEFAULT_MACHINE: Machine = { ...(coreValues.machine.defaults as Machine), toolChangeSeconds: 0 };
/** Machines whose limits can be filled in with one click. */
export const MACHINE_PRESETS: Machine[] = [DEFAULT_MACHINE, { ...DEFAULT_MACHINE, name: "Carvera", maxRpm: 15000, travel: [360, 240] }];
/** The most a tool change may be said to take, seconds. */
export const MAX_TOOL_CHANGE_SECONDS = coreValues.machine.maxToolChangeSeconds;

/** The app's own clearances and tabs: the values the core gives a project file that has none. */
export const DEFAULT_SETUP: Setup = withoutHelixWhenOff(coreValues.setup.defaults as Setup);

/** A setup with `helix` left out when it is off, so a setup that never had it reads and is written as it was. */
function withoutHelixWhenOff(setup: Setup): Setup {
  const { helix, ...rest } = setup;
  return helix ? { ...rest, helix } : rest;
}

/** The clearances that are numbers: each has a range. */
export type SetupNumberKey = Exclude<keyof Setup, "rampByMaterial" | "helix">;

/** The range each clearance may take, as the core checks them. The plunge height is also capped by the travel height. */
export const SETUP_LIMITS = Object.fromEntries(
  (Object.keys(coreValues.setup.defaults) as SetupNumberKey[])
    .filter((key) => (key as string) !== "rampByMaterial" && (key as string) !== "helix")
    .map((key) => [key, [coreValues.setup.lowest[key], coreValues.setup.highest[key]]]),
) as Record<SetupNumberKey, [number, number]>;

/** A V-carve inlay's finer points: the value each has unless the inlay says otherwise, and the range it may take. */
export const VCARVE_TUNING = coreValues.vcarve as Record<"floorRidge" | "reliefKeep" | "trimDepth", { default: number; range: [number, number] }>;

/** Reads the toolpath defaults kept in browser storage; anything unusable in them falls back to the app's value. */
export function readSetup(text: string | undefined): Setup {
  let stored: Partial<Setup> = {};
  try {
    const parsed: unknown = text ? JSON.parse(text) : null;
    if (parsed && typeof parsed === "object") stored = parsed as Partial<Setup>;
  } catch {
    // Not JSON: the app's values.
  }
  const out: Setup = { ...DEFAULT_SETUP };
  if (typeof stored.rampByMaterial === "boolean") out.rampByMaterial = stored.rampByMaterial;
  if (stored.helix === true) out.helix = true;
  for (const key of Object.keys(SETUP_LIMITS) as SetupNumberKey[]) {
    const v = stored[key];
    const [low, high] = SETUP_LIMITS[key];
    if (typeof v === "number" && Number.isFinite(v) && v >= low && v <= high) out[key] = v;
  }
  out.plungeClearance = Math.min(out.plungeClearance, out.safeHeight);
  return out;
}

/** The steps whose end mill can go down round a helix: the ones that clear an area. A contour and a cut-out ramp along their own outline, and a chamfer, a drilling and an engraving go straight down. */
export function helixApplies(type: string): boolean {
  return type === "pocket" || type === "vcarve" || type === "flat" || type === "facing";
}

/** A setup with what a field of the page changed, as it is: `helix` turned off is left out, not written as false. */
export function mergeSetup(had: Setup, change: Partial<Setup>): Setup {
  const out: Setup = { ...had, ...change };
  if (!out.helix) delete out.helix;
  return out;
}

export function sameSetup(a: Setup, b: Setup): boolean {
  return a.rampByMaterial === b.rampByMaterial && !!a.helix === !!b.helix && (Object.keys(SETUP_LIMITS) as SetupNumberKey[]).every((key) => a[key] === b[key]);
}

/**
 * A step's clearances and tabs with a change made to some of them, as the fields of its panel make it: each number is checked against the
 * core's limits, and the plunge height is kept within the travel height. Throws the sentence that says what is wrong.
 */
export function withSetupChange(had: Setup, change: Partial<Record<keyof Setup, unknown>>): Setup {
  const out: Setup = { ...had };
  for (const [key, value] of Object.entries(change)) {
    if (key === "rampByMaterial") {
      if (typeof value !== "boolean") throw new Error("setup.rampByMaterial must be true or false.");
      out.rampByMaterial = value;
      continue;
    }
    if (key === "helix") {
      if (typeof value !== "boolean") throw new Error("setup.helix must be true or false.");
      if (value) out.helix = true;
      else delete out.helix;
      continue;
    }
    if (!Object.hasOwn(SETUP_LIMITS, key))
      throw new Error(`setup.${key} is not a setting. It has: ${[...Object.keys(SETUP_LIMITS), "rampByMaterial", "helix"].join(", ")}.`);
    const [low, high] = SETUP_LIMITS[key as SetupNumberKey];
    if (typeof value !== "number" || !Number.isFinite(value) || value < low || value > high)
      throw new Error(`setup.${key} must be a number from ${low} to ${high}.`);
    out[key as SetupNumberKey] = value;
  }
  if (out.plungeClearance > out.safeHeight)
    throw new Error(`setup.plungeClearance, ${out.plungeClearance}, cannot be above setup.safeHeight, ${out.safeHeight}: the tool cannot start its plunge higher than it travels.`);
  return out;
}

/** The clearances and tabs an inlay's files are cut with. */
export function stepSetup(step: Step, project: Project): Setup {
  return step.setup ?? project.setup;
}

/** The machine as it is kept in browser storage: with the mark of the defaults its sizes left out are read as. */
export const storedMachine = (machine: Machine): string => JSON.stringify({ ...machine, axisDefaults: DEFAULTS_VERSION });

/** Writes the machine to the store as `readMachine` reads it: every write of it goes through here. */
export const saveMachine = <T>(put: (key: "machine", value: string) => T, machine: Machine): T => put("machine", storedMachine(machine));

/**
 * Reads the machine kept in browser storage; anything unusable in it falls back to the usual value. One stored with no mark of the
 * measured defaults keeps the meaning it was written with.
 */
export function readMachine(text: string | undefined): Machine {
  let stored: Partial<Machine> & { axisDefaults?: unknown } = {};
  try {
    const parsed: unknown = text ? JSON.parse(text) : null;
    if (parsed && typeof parsed === "object") stored = parsed as typeof stored;
  } catch {
    // Not JSON: the usual machine.
  }
  const positive = (v: unknown, usual: number) => (typeof v === "number" && Number.isFinite(v) && v > 0 ? v : usual);
  const whole = (v: unknown, usual: number, most: number) => (Number.isInteger(v) && (v as number) >= 1 && (v as number) <= most ? (v as number) : usual);
  const d = DEFAULT_MACHINE;
  const travel = Array.isArray(stored.travel) ? stored.travel : [];
  const optional = (v: unknown, most: number) => (typeof v === "number" && Number.isFinite(v) && v > 0 && v <= most ? v : undefined);
  const h = MACHINE_HOLDING;
  const machine: Machine = {
    name: typeof stored.name === "string" && stored.name.trim() !== "" ? stored.name : d.name,
    minRpm: whole(stored.minRpm, d.minRpm, 1_000_000),
    maxRpm: whole(stored.maxRpm, d.maxRpm, 1_000_000),
    rapidRate: positive(stored.rapidRate, d.rapidRate),
    travel: [positive(travel[0], d.travel[0]), positive(travel[1], d.travel[1])],
    firstTool: whole(stored.firstTool, d.firstTool, 99),
    toolChangeSeconds:
      typeof stored.toolChangeSeconds === "number" && stored.toolChangeSeconds >= 0 && stored.toolChangeSeconds <= MAX_TOOL_CHANGE_SECONDS ? stored.toolChangeSeconds : 0,
  };
  return withMachineChange(machine, {
    holderDiameter: optional(stored.holderDiameter, h.holderDiameter.max),
    holderHeight: optional(stored.holderHeight, h.holderHeight.max),
    spindleDiameter: optional(stored.spindleDiameter, h.spindleDiameter.max),
    spindleLeft: optional(stored.spindleLeft, MOST_HOUSING_SIDE),
    spindleRight: optional(stored.spindleRight, MOST_HOUSING_SIDE),
    minGrip: optional(stored.minGrip, h.minGrip.max),
    axis: readAxis(typeof stored.axisDefaults === "number" && stored.axisDefaults >= DEFAULTS_VERSION ? stored.axis : beforeDefaults(stored.axis)),
  });
}

/** The machine with a change applied. A field the change sets to undefined is dropped, not kept as a null or an undefined. */
export function withMachineChange(machine: Machine, change: Partial<Machine>): Machine {
  const next: Record<string, unknown> = { ...machine, ...change };
  for (const key of Object.keys(next)) if (next[key] === undefined || next[key] === null) delete next[key];
  // A module with no size typed is none.
  if (next.axis !== undefined && Object.values(next.axis as object).every((v) => v === undefined)) delete next.axis;
  // The spindle's width says nothing without the holder's height, and the core refuses a machine that has one without the other.
  if (next.holderHeight === undefined) delete next.spindleDiameter;
  return next as unknown as Machine;
}

/** The smallest difference from a part the check says unless a project says otherwise, mm, and what it may be set to: the core's. */
export const SMALLEST_SAID = coreValues.check.smallest.default;
export const SMALLEST_SAID_RANGE = coreValues.check.smallest.range as [number, number];

/** The smallest difference from a part the check says, mm: the project's own where it is one the core takes, else the usual. */
export function smallestSaid(project: Pick<Project, "check">): number {
  const smallest = project.check?.smallest;
  const [lo, hi] = SMALLEST_SAID_RANGE;
  return typeof smallest === "number" && smallest >= lo && smallest <= hi ? smallest : SMALLEST_SAID;
}

export function newProject(name = "Untitled"): Project {
  return { id: newId(), name, design: null, steps: [], tools: [], base: { thickness: 18, material: "hardwood" }, machine: DEFAULT_MACHINE, setup: DEFAULT_SETUP, rampDefaults: true };
}

/** The name a copy of a project gets: the first of "X copy", "X copy 2", … that no project in `taken` has. */
export function copyName(name: string, taken: string[]): string {
  const base = `${name.replace(/ copy( \d+)?$/, "") || "Untitled"} copy`;
  for (let n = 1; ; n++) {
    const candidate = n === 1 ? base : `${base} ${n}`;
    if (!taken.includes(candidate)) return candidate;
  }
}

/** A copy of a project under an id of its own, to be kept beside the one it was made from. */
export function duplicateProject(project: Project, taken: string[]): Project {
  return { ...project, id: newId(), name: copyName(project.name, taken) };
}

/** How deep a new facing goes where no part says (`facingDepthToPart`), mm. */
export const DEFAULT_FACING_DEPTH = 0.5;

export function defaultInlay(type: StepType): Task {
  switch (type) {
    case "vcarve":
      return { type, engagementDepth: 3, glueGap: 0.3, sawGap: 1.5, clearingToolIds: [], vbitToolId: null, plugMargin: 8, plugThickness: 10, cutOut: false, tabs: true, relief: true };
    case "flat":
      return { type, pocketDepth: 3, allowance: 0.1, tabs: false, clearingToolIds: [], insertThickness: 4, insertMargin: 8, insertStyle: "loose", sawGap: 1.5, cutOut: false };
    case "pocket":
      return { type, depth: 3, pattern: "offset", clearingToolIds: [] };
    case "facing":
      return { type, above: 0, depth: DEFAULT_FACING_DEPTH, margin: 0, pattern: "raster", toolId: null };
    case "contour":
      return { type, side: "outside", depth: null, tabs: true, toolId: null };
    case "chamfer":
      return { type, side: "outside", width: 1, toolId: null };
    case "drill":
      return { type, depth: null, toolId: null };
    case "finish":
      // The core's default step (`Finish::default`): a ridge of 0.01 mm, along X, slopes and curves only. Tied and down to the part, always.
      return { type, along: "x", ridge: 0.01, everything: false, toolId: null, fromModel: { toModel: {} } };
    case "thread":
      // A 3 mm thread, as the core's default step (`Task::default_thread`).
      return { ...(coreValues.thread.defaults as ThreadOp) };
    case "glue":
      return { type, inlayId: "" };
    case "saw":
      return { type, inlayId: "", leave: 1.5 };
    case "turn":
      // About Y, as a turn is first added: left and right swap.
      return { type, about: "y", angle: 180 };
    case "lathe":
      return { type, model: 0, clearingToolIds: [], allowance: 0.2, ridge: 0.02 };
    case "part_off":
      return { type, model: 0, toolId: null, neck: 2 };
    case "grooves":
      return { type, model: 0, picked: [], clearingToolIds: [], ridge: 0.02 };
    case "bar_thread":
      // The core's default step (`BarThread::new`): a bought screw of the size a thread in a hole starts with.
      return { type, model: 0, diameter: coreValues.thread.defaults.diameter, pitch: coreValues.thread.defaults.pitch, hand: "right", starts: 1, fit: "as_bought", thinner: 0, toolId: null, ridge: 0.02 };
  }
}

/** How far a chamfering V-bit's tip is kept clear of the edge unless the chamfer says otherwise, mm, and the most it may be. */
export const DEFAULT_TIP_CLEARANCE = coreValues.chamfer.tipClearance.default;
export const MAX_TIP_CLEARANCE = coreValues.chamfer.tipClearance.max;

/** How far past the edge a facing's tool goes when it is first set to stop past it, mm, and the most it may. */
export const DEFAULT_STOP_PAST = coreValues.facing.stopPast.default;
export const MAX_STOP_PAST = coreValues.facing.stopPast.max;

/** What each kind of step is called. */
export const STEP_LABELS: Record<StepType, string> = {
  vcarve: "V-carve inlay",
  flat: "Flat inlay",
  pocket: "Pocket",
  facing: "Facing",
  contour: "Contour",
  chamfer: "Chamfer",
  drill: "Drilling",
  thread: "Thread",
  finish: "Finish to the model",
  glue: "Glue-up",
  saw: "Sawing off",
  turn: "Turn over",
  lathe: "Lathe profile",
  grooves: "Grooves",
  bar_thread: "Thread on the bar",
  part_off: "Part off",
};

/** True for an inlay, which has a second part; false for a plain operation on the stock. */
export function isInlay(inlay: Task): inlay is TrueInlay {
  return inlay.type === "vcarve" || inlay.type === "flat";
}

/** True for a step done by hand, which has no file and no tools: a glue-up, a sawing off, or a turn of the material. */
export function isByHand(inlay: Task): inlay is GlueStep | SawStep | TurnStep {
  return inlay.type === "glue" || inlay.type === "saw" || inlay.type === "turn";
}

/** True for a step done by hand for an inlay, which goes with it: a glue-up or a sawing off. A turn is by hand but is of no inlay. */
export function isInlayBound(inlay: Task): inlay is GlueStep | SawStep {
  return inlay.type === "glue" || inlay.type === "saw";
}

/** True for an inlay whose second part is one plug on a backer: a V-carve inlay, or a flat one made that way. */
export function hasBacker(inlay: Task): boolean {
  return inlay.type === "vcarve" || (inlay.type === "flat" && inlay.insertStyle === "backer");
}

/**
 * The step that saws the backer off an inlay's glued-in plug. What it leaves
 * standing starts at the saw gap: the saw runs somewhere in it, and at worst
 * right under the backer. Null where there is nothing to saw (see canSaw).
 */
export function sawStep(owner: Step, existing: Step[]): Step | null {
  if (!canSaw(owner.task)) return null;
  let name = `Saw the backer off ${owner.name}`;
  for (let n = 2; existing.some((j) => j.name === name); n++) name = `Saw the backer off ${owner.name} ${n}`;
  return { id: newId(), name, material: owner.material, regionIds: [], task: { type: "saw", inlayId: owner.id, leave: sawRoom(owner.task) } };
}

/**
 * Whether an inlay has a backer a saw step can be made for: one that does not
 * lie below the stock's surface, since a saw cannot leave less than nothing.
 */
export function canSaw(inlay: Task): boolean {
  return hasBacker(inlay) && sawRoom(inlay) >= 0;
}

/**
 * How far above the stock's surface the backer of an inlay's plug lies once
 * glued in: the saw gap, less how deep the surface its pocket is cut into
 * lies. At 0 or under, there is no room for a saw that rides on the stock.
 */
export function sawRoom(inlay: Task): number {
  if (!isInlay(inlay)) return 0;
  return Math.round((inlay.sawGap - (inlay.startDepth ?? 0)) * 100) / 100;
}

/** The step that saws this inlay's backer off, if the list has one. */
export function sawOf(owner: Step, steps: Step[]): Step | undefined {
  return steps.find((j) => j.task.type === "saw" && j.task.inlayId === owner.id);
}

/**
 * The step that glues an inlay's plug or inserts into its pocket. From it
 * on, the stock has them in it for the steps below it in the list.
 * Null for a plain operation.
 */
export function glueStep(owner: Step, existing: Step[]): Step | null {
  if (!isInlay(owner.task)) return null;
  let name = `Glue in ${owner.name}`;
  for (let n = 2; existing.some((j) => j.name === name); n++) name = `Glue in ${owner.name} ${n}`;
  return { id: newId(), name, material: owner.material, regionIds: [], task: { type: "glue", inlayId: owner.id } };
}

/** The step that glues this inlay in, if the list has one. */
export function glueOf(owner: Step, steps: Step[]): Step | undefined {
  return steps.find((j) => j.task.type === "glue" && j.task.inlayId === owner.id);
}

/** The list without a step, and without the glue-up of an inlay that is gone. */
export function withoutStep(steps: Step[], id: string): Step[] {
  return withoutOrphans(steps.filter((j) => j.id !== id));
}

/** The list without the steps done by hand whose inlay is not in it, or has no backer left to saw off. The same list when there are none. */
export function withoutOrphans(steps: Step[]): Step[] {
  const kept = steps.filter((j) => {
    const task = j.task;
    if (!isInlayBound(task)) return true;
    const inlay = steps.find((other) => other.id === task.inlayId);
    return inlay !== undefined && isInlay(inlay.task) && (task.type !== "saw" || hasBacker(inlay.task));
  });
  return kept.length === steps.length ? steps : kept;
}

/**
 * Whether a step is left out of the list as it is cut: it is suppressed, or
 * it is done by hand for an inlay that is, which leaves nothing to glue in
 * or saw off. As the core has it.
 */
export function isSuppressed(step: Step, steps: Step[]): boolean {
  if (step.suppressed) return true;
  const task = step.task;
  return isInlayBound(task) && steps.some((j) => j.id === task.inlayId && j.suppressed === true);
}

/** The list with a step suppressed, or no longer. */
export function withSuppressed(steps: Step[], id: string, suppressed: boolean): Step[] {
  return steps.map((j) => {
    if (j.id !== id) return j;
    const { suppressed: _, ...rest } = j;
    return suppressed ? { ...rest, suppressed: true } : rest;
  });
}

/**
 * Which file for the stock each line of the list goes into, counted from 1:
 * the lines from one step done by hand to the next share a file. Null for a
 * step done by hand, and for one that is suppressed, which does not end a
 * file either. As the core numbers them.
 */
export function fileNumbers(steps: Step[]): (number | null)[] {
  let number = 0;
  let open = false;
  return steps.map((step) => {
    if (isSuppressed(step, steps)) return null;
    if (isByHand(step.task)) {
      open = false;
      return null;
    }
    if (!open) number++;
    open = true;
    return number;
  });
}

/** The list with a step put in right after another, or at the end when that one is not there. */
export function insertAfter(steps: Step[], afterId: string | undefined, step: Step): Step[] {
  const at = steps.findIndex((j) => j.id === afterId);
  return at < 0 ? [...steps, step] : [...steps.slice(0, at + 1), step, ...steps.slice(at + 1)];
}

/**
 * A copy of an inlay or operation, with every setting of the one it is made
 * from. A copied inlay has no shapes, since a shape can be in one inlay only.
 * Null for a glue-up or a sawing off, of which an inlay has one. A turn is copied.
 */
export function duplicateStep(step: Step, existing: Step[]): Step | null {
  if (isInlayBound(step.task)) return null;
  const copy = structuredClone(step);
  // A copy tied to the model is tied as its step is; what was cut when that step was last made is that step's own.
  const tie = "fromModel" in copy.task ? copy.task.fromModel : undefined;
  if (tie?.built) delete tie.built;
  if (tie?.builtLevels) delete tie.builtLevels;
  return { ...copy, id: newId(), name: copyName(step.name, existing.map((j) => j.name)), regionIds: isInlay(step.task) ? [] : copy.regionIds };
}

/** Colours for inlays from before they had one of their own, by position in the list. */
const OLD_STEP_COLORS = ["#c2552d", "#2f7f6f", "#8a5fbf", "#b8892b", "#3f78b5", "#b04a7a"];

/** The colour an inlay is drawn in. */
export function stepColor(step: Step, steps: Step[]): string {
  return step.color ?? OLD_STEP_COLORS[Math.max(0, steps.indexOf(step)) % OLD_STEP_COLORS.length];
}

/** The colour the stock's material suggests for it: by the material the feeds model knows it as (`feedMaterial`). */
export function suggestedColorOf(material: Material, lists: ToolLists): string {
  return suggestedStockColor(feedMaterial(material, lists));
}

/** The colour the stock is shown in: the one picked by hand, else the one its material suggests. */
export function stockColor(project: Project, lists: ToolLists): string {
  return project.base.color ?? suggestedColorOf(project.base.material, lists);
}

/**
 * What the stock's colour is kept as when `color` is picked: nothing, for the colour its material suggests (so that it goes on
 * following the material, as before a colour is picked), else the colour.
 */
export function pickedStockColor(material: Material, lists: ToolLists, color: string): string | undefined {
  const c = color.toLowerCase();
  return c === suggestedColorOf(material, lists) ? undefined : c;
}

/** A new step; an inlay is given a colour that stands out from the stock's, `stock`, and that no other inlay has. */
export function newStep(type: StepType, regionIds: number[], existing: Step[], setup: Setup, stock: string = DEFAULT_STOCK_COLOR): Step {
  // A finishing step's name is short, as its label is long.
  const label = type === "finish" ? "Finish" : STEP_LABELS[type];
  let n = existing.filter((j) => j.task.type === type).length + 1;
  while (existing.some((j) => j.name === `${label} ${n}`)) n++;
  const step: Step = { id: newId(), name: `${label} ${n}`, material: "hardwood", regionIds, setup, task: defaultInlay(type) };
  if (isInlay(step.task)) {
    step.color = newInlayColor(stock, existing.map((j) => j.color));
  }
  return step;
}

/**
 * How far a glued-in part of an inlay stands above the stock's surface (under
 * 0: how far below it its top lies), how far its blank reaches beyond its
 * shapes, and how deep the surface its pocket is cut into lies, `floor`, 0
 * for the stock's own. Null for a plain operation.
 */
export function standingPart(owner: Step): { above: number; margin: number; floor: number; what: "plug" | "inserts" } | null {
  const inlay = owner.task;
  if (inlay.type !== "vcarve" && inlay.type !== "flat") return null;
  const floor = inlay.startDepth ?? 0;
  if (inlay.type === "vcarve") return { above: inlay.plugThickness - inlay.engagementDepth - floor, margin: inlay.plugMargin, floor, what: "plug" };
  const above = inlay.insertThickness - inlay.pocketDepth - floor;
  return inlay.insertStyle === "backer" ? { above, margin: inlay.insertMargin, floor, what: "plug" } : { above, margin: 1, floor, what: "inserts" };
}

/** Without the last bits that arithmetic in binary leaves behind: 4.63 − 3 − 1.5 is 0.13. */
const exact = (mm: number) => Math.round(mm * 1e6) / 1e6;

/**
 * How thick the backer of an inlay's plug comes out: what is left of its
 * board above the floor cut round the shapes. Null for loose inserts, which
 * have none; nothing or less when the board is too thin for the plug.
 */
export function backerOf(inlay: TrueInlay): number | null {
  if (inlay.type === "vcarve") return exact(inlay.plugThickness - inlay.engagementDepth - inlay.sawGap);
  return inlay.insertStyle === "backer" ? exact(inlay.insertThickness - inlay.pocketDepth - inlay.sawGap) : null;
}

/** How thick a tab is asked to be on a board: the thickness set, or half the board if that is less. As the core has it. */
export function tabThicknessOn(setup: Setup, board: number): number {
  return Math.min(board / 2, setup.tabThickness);
}

/** A plug's backer that falls short: by how much, and the numbers that would mend it. */
export interface BackerShort {
  /** How thick the backer comes out, mm. Nothing or less when none is left. */
  backer: number;
  /** How thick the tabs were asked to be, when it is the tabs that come out thinner. Null when no backer is left at all. */
  tabs: number | null;
  /** The saw gap that leaves enough backer with the board as it is, or null when none would. */
  sawGap: number | null;
  /** The board that leaves enough backer with the saw gap as it is. */
  board: number;
}

/**
 * What is wrong with the backer of an inlay's plug, or null when nothing is:
 * none is left, or the plug is cut out of a larger board with tabs and the
 * backer is thinner than they are asked to be. The floor round a plug on a
 * backer is cut right out to its edge, so there a tab is no thicker than the
 * backer. The numbers offered leave tabs of the thickness set.
 */
export function backerShort(inlay: TrueInlay, setup: Setup): BackerShort | null {
  const backer = backerOf(inlay);
  if (backer === null) return null;
  const flat = inlay.type === "flat";
  const board = flat ? inlay.insertThickness : inlay.plugThickness;
  const pocket = flat ? inlay.pocketDepth : inlay.engagementDepth;
  const tabbed = flat && inlay.cutOut && inlay.tabs;
  const asked = tabThicknessOn(setup, board);
  if (backer > 0 && !(tabbed && backer < asked - 1e-9)) return null;
  // Enough for the tabs where there are any, and otherwise a millimetre to hold the shapes together.
  const wanted = tabbed ? asked : 1;
  // In hundredths, rounded so that what is offered never falls short itself.
  const sawGap = Math.floor(exact(board - pocket - wanted) * 100) / 100;
  // A V-carve plug needs some gap to be sawn off in.
  const least = flat ? 0 : 0.01;
  return {
    backer,
    tabs: backer > 0 ? asked : null,
    sawGap: sawGap >= least ? sawGap : null,
    // Half a thicker board is more than the thickness set, so that is what its tabs get.
    board: Math.ceil(exact(pocket + inlay.sawGap + (tabbed ? setup.tabThickness : wanted)) * 100) / 100,
  };
}

/** How high something stands, said from the stock's surface: "2 mm above" or "1 mm below". */
export function aboveOrBelow(mm: number): string {
  const v = Math.round(mm * 100) / 100;
  return v < 0 ? `${fmt(-v)} mm below` : `${fmt(v)} mm above`;
}

/**
 * The numbers of a facing that trims a glued-in part flush with the surface
 * its pocket was cut into: from the top of the part, above the stock's
 * surface or below it, down to that surface.
 */
export function flushTrim(part: { above: number; floor: number }): { above: number; startDepth?: number; depth: number } {
  const above = Math.round(part.above * 100) / 100;
  return above > 0 ? { above, depth: part.floor } : { above: 0, startDepth: -above > 0 ? -above : undefined, depth: part.floor };
}

/**
 * A facing that trims an inlay's glued-in plug flush with the stock: over
 * the plug's blank, from the top of its backer down to the surface. In the
 * plug's material, since that is what it cuts. Null for an inlay without a plug
 * on a backer (loose inserts, a plain operation) and for a plug that does
 * not stand above the surface.
 */
export function trimFacing(owner: Step, existing: Step[], setup: Setup): Step | null {
  const part = standingPart(owner);
  if (!part || part.what !== "plug" || !(part.above + part.floor > 0) || owner.regionIds.length === 0) return null;
  const step = newStep("facing", [...owner.regionIds], existing, setup);
  let name = `Trim ${owner.name}`;
  for (let n = 2; existing.some((j) => j.name === name); n++) name = `Trim ${owner.name} ${n}`;
  return {
    ...step,
    name,
    // The height is taken from the list and the margin from the inlay, so that both follow it; the numbers are what is used by hand.
    // A plug whose top is below the stock's surface is trimmed from there: nothing of it stands for the list to find.
    task: { type: "facing", ...flushTrim(part), ...(part.above > 0 ? { aboveAuto: true } : {}), margin: part.margin, marginAuto: true, pattern: "raster", toolId: null },
  };
}

/**
 * The margin a facing that takes it from the inlays is cut with: the widest
 * plug margin of the inlays its shapes belong to, as the core works it out.
 * Null when they belong to none with a plug on a backer.
 */
export function inlayMargin(step: Step, steps: Step[]): number | null {
  const margins = steps
    .filter((other) => other.regionIds.some((id) => step.regionIds.includes(id)))
    .map((other) => (other.task.type === "vcarve" ? other.task.plugMargin : other.task.type === "flat" && other.task.insertStyle === "backer" ? other.task.insertMargin : null))
    .filter((m): m is number => m !== null);
  return margins.length > 0 ? Math.max(...margins) : null;
}

/**
 * The facing that trims this inlay's plug, if the project has one: a facing
 * over exactly the inlay's shapes that starts above the surface, or takes
 * where it starts from the list.
 */
export function trimOf(owner: Step, steps: Step[]): Step | undefined {
  const shapes = new Set(owner.regionIds);
  const after = steps.indexOf(owner);
  // One that starts below the surface counts only below the inlay: one above it may be what lowered the surface it is cut into.
  return steps.find((j, i) => j.task.type === "facing" && (j.task.above > 0 || j.task.aboveAuto === true || ((j.task.startDepth ?? 0) > 0 && i > after)) && j.regionIds.length === shapes.size && j.regionIds.every((id) => shapes.has(id)));
}

export function stepToolIds(step: Step): string[] {
  const inlay = step.task;
  const ids: (string | null)[] =
    inlay.type === "vcarve"
      ? [...inlay.clearingToolIds, inlay.vbitToolId]
      : inlay.type === "flat" || inlay.type === "pocket" || inlay.type === "lathe" || inlay.type === "grooves"
        ? [...inlay.clearingToolIds]
        : inlay.type === "glue" || inlay.type === "saw" || inlay.type === "turn"
          ? []
          : [inlay.toolId];
  if (step.cutOutToolId !== undefined && cutsPlugOut(inlay)) ids.push(step.cutOutToolId);
  return [...new Set(ids.filter((id): id is string => id !== null))];
}

/** Whether the inlay's plug is cut out of a larger board as the last step of its file. */
export function cutsPlugOut(inlay: Task): boolean {
  return isInlay(inlay) && inlay.cutOut && (inlay.type === "vcarve" || inlay.insertStyle === "backer");
}

/** How deep the cut that frees a plug from its board goes. */
export function cutOutDepth(step: Step, project: Project): number {
  const board = step.task.type === "vcarve" ? step.task.plugThickness : step.task.type === "flat" ? step.task.insertThickness : 0;
  return board + stepSetup(step, project).throughCut;
}

/**
 * What has to be chosen before a step's files can be made, or null when nothing is missing. With the drawing, also what of its
 * shapes the core refuses whatever the numbers: shapes lost from their part or of a part that is gone, and with `toolOf`, which
 * gives a tool by its id, a V-bit on a contour tied to the model that holds a cut right through: with the stock's `thickness`, also
 * one through to a depth typed. `waiting`: the step holds a part's shapes of a face not up where it stands (`waitingOf`), which is said first.
 */
export function missingFor(step: Step, design: Design | null = null, toolOf?: (id: string | null) => Tool | undefined, thickness?: number, waiting?: { detail: string } | null): string | null {
  const inlay = step.task;
  // A lathe profile, grooves, a thread on the bar and a parting off are of a part, not of shapes of it.
  if (step.regionIds.length === 0 && inlay.type !== "facing" && inlay.type !== "lathe" && inlay.type !== "part_off" && inlay.type !== "grooves" && inlay.type !== "bar_thread" && !isByHand(inlay)) return `Click shapes in the drawing to add them to this ${isInlay(inlay) ? "inlay" : "operation"} first.`;
  // Shapes of a face that is not up where the step stands (`stepWaiting`): no file is asked of the core.
  if (waiting) return waiting.detail;
  const shapes = shapesProblem(step, design);
  if (shapes) return shapes;
  const downToPart = downToPartProblem(step, design);
  if (downToPart) return downToPart;
  if (toolOf && inlay.type === "contour") {
    const vbit = vbitProblem(step, design, toolOf(inlay.toolId), thickness);
    if (vbit) return vbit;
  }
  switch (inlay.type) {
    case "vcarve":
      return inlay.vbitToolId === null ? "Choose a V-bit first, under Material and tools." : null;
    case "chamfer":
      return inlay.toolId === null ? "Choose a V-bit or a corner-rounding bit first." : null;
    case "flat":
      return inlay.clearingToolIds.length === 0 ? "Choose an end mill first, under Material and tools." : null;
    case "pocket":
      return inlay.clearingToolIds.length === 0 ? "Choose an end mill first." : null;
    case "facing":
      return inlay.toolId === null
        ? "Choose an end mill first."
        : (inlay.startDepth ?? 0) > 0
          ? inlay.depth <= (inlay.startDepth ?? 0)
            ? "Give a depth below the surface deeper than where it starts."
            : null
          : !inlay.aboveAuto && inlay.above + inlay.depth <= 0
            ? "Give a start above the surface, a depth below it, or both."
            : null;
    case "contour":
      return inlay.toolId === null ? "Choose an end mill, a ball end mill or a V-bit first." : null;
    case "drill":
      return inlay.toolId === null ? "Choose a drill or an end mill first." : null;
    case "thread":
      return inlay.toolId === null ? "Choose a thread mill first." : null;
    case "finish":
      return inlay.toolId === null ? "Choose a ball end mill first." : null;
    case "lathe":
      return inlay.clearingToolIds.length === 0 ? "Choose a flat end mill first." : null;
    case "part_off":
      return inlay.toolId === null ? "Choose a flat end mill first." : null;
    case "grooves":
      return inlay.picked.length === 0 ? "Click grooves on the part in 3D first." : inlay.clearingToolIds.length === 0 ? "Choose a mill first." : null;
    case "bar_thread":
      // The core's own line where neither a peg nor a drawn thread is picked (`said::NO_PEG`).
      if (inlay.drawn === undefined && (inlay.from === undefined || inlay.to === undefined)) return "No peg is picked: pick the peg the thread goes on, or type from where to where it goes.";
      return inlay.toolId === null ? "Choose a V cutter first." : null;
    case "glue":
    case "saw":
    case "turn":
      return null;
  }
}

/** The first of a step's tools that has no cutting settings for what the step cuts, as a sentence; null when all have. */
export function missingSettings(step: Step, tools: Tool[], lists: ToolLists, project: Project): string | null {
  for (const id of stepToolIds(step)) {
    const tool = tools.find((t) => t.id === id);
    for (const material of stepMaterials(step, project)) {
      if (tool && !tool.cutting.some((c) => c.material === material)) {
        return `"${tool.name}" has no cutting settings for ${materialLabel(material, lists).toLowerCase()}. Add them in the tool list, or choose another tool.`;
      }
    }
  }
  return null;
}

/**
 * What a step cuts, which chooses the cutting settings of its tools, as the
 * core works it out: the stock's material, except for the plug or insert of
 * an inlay, which is in the inlay's own material, and for a facing that starts
 * above the surface over an inlay's shapes, which trims that inlay's plug.
 */
export function stepMaterial(step: Step, project: Project, part: "pocket" | "plug" = "pocket"): Material {
  if (isInlay(step.task)) return part === "plug" ? step.material : project.base.material;
  const owner = trimmedInlay(step, project);
  return owner ? owner.material : project.base.material;
}

/** The inlay whose glued-in plug a facing trims: the first one its shapes belong to, when it starts above the surface. */
export function trimmedInlay(step: Step, project: Project): Step | undefined {
  if (step.task.type !== "facing" || !(step.task.aboveAuto === true || step.task.above > 0)) return undefined;
  return project.steps.find((other) => isInlay(other.task) && other.regionIds.some((id) => step.regionIds.includes(id)));
}

/** Every material a step's tools cut: the stock's, and for an inlay in another material, that of its plug. */
export function stepMaterials(step: Step, project: Project): Material[] {
  const stock = stepMaterial(step, project);
  return isInlay(step.task) && step.material !== stock ? [stock, step.material] : [stock];
}

/** The numbers of a cutting row a step can change, in the order they are shown. */
export const CUT_FIELDS: { key: keyof CutOverride; label: string; unit: string; short: string }[] = [
  { key: "rpm", label: "Speed", unit: "rpm", short: "rpm" },
  { key: "feed", label: "Feed", unit: "mm/min", short: "feed" },
  { key: "plunge", label: "Plunge", unit: "mm/min", short: "plunge" },
  { key: "stepover", label: "Stepover", unit: "mm", short: "over" },
  { key: "stepdown", label: "Stepdown", unit: "mm", short: "down" },
];

/** A tool's row for a material: its plain one, or the one for a profile. */
export function cutRow(tool: Tool, material: Material, profile: string | undefined): CuttingSettings | undefined {
  return tool.cutting.find((c) => c.material === material && (c.profile ?? undefined) === profile);
}

/** How many of a row's numbers a step changes. */
export function changedCount(change: CutOverride | undefined): number {
  return change ? CUT_FIELDS.filter((f) => change[f.key] !== undefined).length : 0;
}

/** What a tool is chosen for in a step, which says which of its profiles to start on. */
export type CutUse = "clearing" | "facing" | "contour" | "chamfer" | "vcarve" | "drill" | "thread" | "finish";

/** Words in a profile's key or name that say what it is for. */
const USE_WORDS: Record<CutUse, RegExp> = {
  clearing: /clear|pocket|rough/,
  facing: /fac(e|ing)|surfac/,
  contour: /slot|contour|outline|cut.?out/,
  chamfer: /chamfer|bevel|edge|round/,
  vcarve: /carv|engrav|inlay/,
  drill: /drill|peck|hole/,
  thread: /thread/,
  finish: /finish|ball|surfac/,
};

/** The kinds of tool a contour runs as a groove along its line, to a depth: as wide as that depth makes it (`groove_kind` in the core). */
export const GROOVE_KINDS: ToolKind[] = ["v_bit", "ball_end"];

/** Whether a contour with this tool is a groove: a V-bit or a ball end mill, neither of which cuts through the stock or leaves tabs. */
export function isGroover(tool: { kind: ToolKind } | undefined): boolean {
  return tool !== undefined && GROOVE_KINDS.includes(tool.kind);
}

/** What such a tool is called in a sentence about what it does not cut: "a V-bit", "a ball end mill" (`groove_kind` in the core). */
export function grooverName(tool: { kind: ToolKind }): string {
  return tool.kind === "ball_end" ? "a ball end mill" : "a V-bit";
}

/** The same as a noun, said alone: "V-bit", "ball end mill". */
export function grooverNoun(tool: { kind: ToolKind }): string {
  return grooverName(tool).replace(/^an? /, "");
}

/** A phrase with its first letter a capital, to start a sentence with. */
export function sentenceCase(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** What of a tool the width of its groove is worked out from. */
export type GrooveBit = Pick<Tool, "kind" | "diameter" | "tipDiameter" | "tipAngle">;

/** The tangent of half a V-bit's angle and half the width of its tip (`vbit_shape` in the core). */
function vShape(bit: GrooveBit): { tan: number; tip: number } {
  return { tan: Math.tan((((bit.tipAngle ?? 90) / 2) * Math.PI) / 180), tip: (bit.tipDiameter ?? 0) / 2 };
}

/** The radius of a ball end mill's ball, as the core's simulation has it (`ToolProfile` in sim/mod.rs): as wide as the tool. Null for any other tool. */
function ballRadius(bit: GrooveBit): number | null {
  return bit.kind === "ball_end" ? bit.diameter / 2 : null;
}

/** How high a ball of radius `ball` is above its tip at `r` from the axis, `R − sqrt(R² − r²)`; beyond the ball Infinity. */
function ballHeight(ball: number, r: number): number {
  if (r > ball + 1e-9) return Infinity;
  const c = Math.min(Math.max(r, 0), ball);
  return (c * c) / (ball + Math.sqrt(Math.max(ball * ball - c * c, 0)));
}

/** How wide the line is that a V-bit or a ball end mill cuts `cut` mm deep, at the level it is cut from (`contour` in build/contour.rs, `cutting_width_at` in the core). */
export function grooveWidth(bit: GrooveBit, cut: number): number {
  const ball = ballRadius(bit);
  if (ball !== null) {
    if (!(cut >= 0)) return 0;
    return 2 * (cut < ball ? Math.min(Math.sqrt(Math.max(cut * (2 * ball - cut), 0)), ball) : ball);
  }
  const { tan, tip } = vShape(bit);
  return 2 * (tip + Math.max(cut, 0) * tan);
}

/**
 * How deep a V-bit or a ball end mill has to cut for a line `width` mm wide: the other way round from `grooveWidth`. 0 for a line
 * no wider than its tip, and for a ball a line wider than the tool, which it cuts at no depth.
 */
export function grooveDepth(bit: GrooveBit, width: number): number {
  const ball = ballRadius(bit);
  if (ball !== null) {
    const deep = ballHeight(ball, Math.max(width, 0) / 2);
    return Number.isFinite(deep) ? deep : 0;
  }
  const { tan, tip } = vShape(bit);
  return tan > 0 ? Math.max(width / 2 - tip, 0) / tan : 0;
}

/**
 * What typing a Line width does: the depth to cut for it (`depth`, null where the width changes nothing, as a V-bit's
 * below its tip) and `held`, the widest the bit cuts, where the width is more than it can: a ball end mill cuts no wider than
 * its diameter, so a wider line is held to it, at the ball's radius deep.
 */
export function lineWidthRule(bit: GrooveBit, width: number): { depth: number | null; held?: number } {
  const ball = ballRadius(bit);
  if (ball !== null && width > 2 * ball + 1e-9) return { depth: ball, held: 2 * ball };
  const deep = grooveDepth(bit, width);
  return { depth: deep > 0 ? deep : null };
}

/**
 * How deep a V-bit or a ball end mill can cut: for a V-bit the height of its cone, or of its cutting edges where they are shorter
 * (`EdgeBit::cut_height` in the core); for a ball end mill its flute length.
 */
export function grooveReach(bit: Tool): number {
  if (bit.kind === "ball_end") return bit.fluteLength ?? Infinity;
  const { tan, tip } = vShape(bit);
  const cone = tan > 0 ? Math.max(bit.diameter / 2 - tip, 0) / tan : Infinity;
  return Math.min(cone, bit.fluteLength ?? Infinity);
}

/** What is wrong with a contour's settings for the tool that cuts it, as a sentence; null when nothing is. A V-bit and a ball end mill neither cut through the stock nor leave tabs. */
export function contourSettingsProblem(task: { depth?: unknown; tabs?: unknown; fromModel?: unknown }, tool: Tool | undefined): string | null {
  if (!tool || !isGroover(tool)) return null;
  const what = grooverName(tool);
  // Tied to the model, a contour cuts to the model's heights, and is not asked for a depth it does not use.
  const tied = task.fromModel !== undefined && task.fromModel !== null;
  if (!tied && typeof task.depth !== "number") return `depth must be a number for ${what}, which does not cut through the stock.`;
  if (task.tabs === true) return `tabs must be false for ${what}, which leaves none.`;
  return null;
}

/**
 * What changes in a contour when `tool` is chosen for it: a V-bit or a ball end mill takes a
 * depth it can cut where the contour went through the stock, 1 mm or as
 * deep as it reaches or half the stock where that is less, and no tabs.
 */
export function contourWithTool(task: ContourOp, tool: Tool | undefined, toolId: string | null, thickness: number): Partial<ContourOp> {
  if (!tool || !isGroover(tool)) return { toolId };
  const depth = task.depth ?? Math.round(Math.min(1, grooveReach(tool), thickness / 2) * 100) / 100;
  return { toolId, depth, tabs: false };
}

/**
 * A contour as an agent has just set it, naming the keys in `said`: where it
 * named a V-bit or a ball end mill and neither a depth nor the tabs, they are what the panel
 * gives on choosing one. What it did name stays, to be refused if it is wrong.
 */
export function contourAsSaid(task: ContourOp, tool: Tool | undefined, said: string[], thickness: number): ContourOp {
  if (!said.includes("toolId")) return task;
  const fit = contourWithTool(task, tool, task.toolId, thickness);
  return {
    ...task,
    ...(fit.depth !== undefined && !said.includes("depth") ? { depth: fit.depth } : {}),
    ...(fit.tabs !== undefined && !said.includes("tabs") ? { tabs: fit.tabs } : {}),
  };
}

/** The sides a contour's tool can run on. With an open line among its shapes, which has no inside and no outside, there is the line alone, for all of them: the other two are shown, and say why they are not to be had. */
export function contourSides(withLines: boolean): { value: "outside" | "inside" | "on"; label: string; off?: string }[] {
  const off = withLines ? "An open line is among the shapes: it has no inside and no outside." : undefined;
  return [
    { value: "outside", label: "Outside the shapes", ...(off ? { off } : {}) },
    { value: "inside", label: "Inside the shapes", ...(off ? { off } : {}) },
    { value: "on", label: "On the line" },
  ];
}

/**
 * Whether a list of tools is opened showing only those with cutting settings
 * for what the step cuts. It is, while some of the tools it would show have
 * them and the tool chosen is not one without, which the filter would hide.
 * `has` says of each tool the list would show whether it has the settings.
 */
export function startingWithSettings(has: boolean[], chosen: boolean | undefined): boolean {
  return has.some(Boolean) && chosen !== false;
}

/**
 * The kind a list of tools of several kinds is opened on: `wanted`, the kind
 * the step is mostly cut with, while tools of it are offered and the tool
 * chosen is not of another kind, which the filter would hide. Null shows all.
 */
export function startingKind(wanted: ToolKind | undefined, offered: ToolKind[], chosen: ToolKind | undefined): ToolKind | null {
  if (wanted === undefined || !offered.includes(wanted) || new Set(offered).size < 2) return null;
  return chosen === undefined || chosen === wanted ? wanted : null;
}

/** The longest a drill may wait between two pecks, seconds (`MAX_PECK_PAUSE` in the core). */
export const MAX_PECK_PAUSE = 30;

/** The length of a drill's point: how far its tip is below where it cuts its full width (`drill_point` in the core). 0 for an end mill, which has none. */
export function drillPoint(drill: Tool): number {
  if (drill.kind === "flat_end") return 0;
  return drill.diameter / 2 / Math.tan((((drill.tipAngle ?? 118) / 2) * Math.PI) / 180);
}

/**
 * How much of a hole whose tip ends `bottom` deep a tool's cutting edges
 * have to reach, as the core has it: a drill's only what it drills, from
 * where it starts to feed, the plunge height `clearance` above where the
 * holes start; an end mill's the whole depth.
 */
export function drillReach(tool: Tool, bottom: number, start = 0, clearance = 0): number {
  return tool.kind === "drill" ? bottom - Math.max(start - clearance, 0) : bottom;
}

/**
 * Whether a tool's cutting edges are too short for a hole whose tip ends
 * `bottom` deep and that starts `start` deep, as the core refuses it: false
 * while the flute length is not known.
 */
export function tooDeepFor(tool: Tool, bottom: number, start = 0, clearance = 0): boolean {
  return tool.fluteLength !== undefined && drillReach(tool, bottom, start, clearance) > tool.fluteLength;
}

/** A drawn hole whose outline lies within this of a circle is one, and a drill within `HOLE_SIZE` of its width is the drill for it, mm (as the core has them). */
const ROUND = 0.1;
const HOLE_SIZE = 0.05;

/** The width a shape is drawn at when it is a circle, as the core measures it for a drilling; null for any other shape. */
export function drawnDiameter(outer: Ring, scale = 1): number | null {
  let [area, cx, cy] = [0, 0, 0];
  for (let k = 0; k < outer.length; k++) {
    const [a, b] = [outer[k], outer[(k + 1) % outer.length]];
    const cross = a[0] * b[1] - b[0] * a[1];
    area += cross;
    cx += (a[0] + b[0]) * cross;
    cy += (a[1] + b[1]) * cross;
  }
  if (Math.abs(area) < 1e-12) return null;
  const [x, y] = [cx / (3 * area), cy / (3 * area)];
  let [near, far] = [Infinity, 0];
  for (let k = 0; k < outer.length; k++) {
    const [a, b] = [outer[k], outer[(k + 1) % outer.length]];
    far = Math.max(far, Math.hypot(a[0] - x, a[1] - y));
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const along = dx * dx + dy * dy > 0 ? Math.min(1, Math.max(0, ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy))) : 0;
    near = Math.min(near, Math.hypot(a[0] + along * dx - x, a[1] + along * dy - y));
  }
  // As it lies on the stock, where a drawing is still scaled as a whole.
  return (far - near) * scale <= ROUND ? (near + far) * scale : null;
}

/**
 * The tool of a tool list that some shapes are drawn to be drilled with: the
 * drill as wide as their circles, when every circle among them is one width
 * and a drill has it, the nearest of several. With `kind` "flat_end", the
 * end mill of that width instead. Undefined when the shapes say nothing, as
 * with no circle among them or circles of two widths.
 */
export function matchingDrill(design: Design, regionIds: number[], tools: Tool[], kind: "drill" | "flat_end" = "drill"): Tool | undefined {
  const widths = design.regions
    .filter((r) => regionIds.includes(r.id) && !r.open)
    .map((r) => drawnDiameter(r.outer, design.scale))
    .filter((d): d is number => d !== null);
  if (widths.length === 0) return undefined;
  const [low, high] = [Math.min(...widths), Math.max(...widths)];
  if (high - low > HOLE_SIZE) return undefined;
  const width = (low + high) / 2;
  return tools.filter((t) => t.kind === kind && Math.abs(t.diameter - width) <= HOLE_SIZE).sort((a, b) => Math.abs(a.diameter - width) - Math.abs(b.diameter - width))[0];
}

/**
 * The tool a new drilling starts with: the drill its circles are drawn for;
 * else the only drill of the list, which needs nothing said of it; else an
 * end mill as wide as the circles, to plunge. Null when the list leaves it
 * open.
 */
export function drillingTool(design: Design | null, regionIds: number[], tools: Tool[]): string | null {
  const drills = tools.filter((t) => t.kind === "drill");
  const drawn = design ? matchingDrill(design, regionIds, tools) : undefined;
  if (drawn) return drawn.id;
  if (drills.length === 1) return drills[0].id;
  return (design && matchingDrill(design, regionIds, tools, "flat_end")?.id) ?? null;
}

/**
 * What is wrong with the numbers a step's settings give, as the core refuses them when a project is kept (project.rs,
 * Task::validate): a sentence, or null when nothing is wrong. With `keys`, only those settings are looked at, so that a
 * step holding a value an older build let through can still be changed in other ways.
 */
export function taskSettingsProblem(given: { type: string }, keys?: readonly string[]): string | null {
  const task = given as { type: string } & Record<string, unknown>;
  const num = (key: string) => (typeof task[key] === "number" && Number.isFinite(task[key]) ? (task[key] as number) : null);
  const rules: [string, (v: number) => boolean, string][] = [];
  const above = (key: string) => rules.push([key, (v) => v > 0, `${key} must be a number greater than 0.`]);
  const orMore = (key: string) => rules.push([key, (v) => v >= 0, `${key} must be a number, 0 or more.`]);
  const within = (key: string, low: number, high: number) =>
    rules.push([key, (v) => v >= low && v <= high, `${key} must be a number from ${low} to ${high}.`]);
  switch (task.type) {
    case "vcarve":
      orMore("startDepth"); above("plugMargin"); above("plugThickness"); above("engagementDepth"); orMore("glueGap"); above("sawGap");
      within("floorRidge", 0.01, 1); within("reliefKeep", 0, 5); within("trimDepth", 0, 2);
      break;
    case "flat":
      orMore("startDepth"); orMore("sawGap"); above("insertThickness"); above("insertMargin"); above("pocketDepth"); orMore("allowance");
      break;
    case "pocket": above("depth"); orMore("startDepth"); break;
    case "facing": orMore("above"); orMore("startDepth"); orMore("margin"); orMore("stopPast"); break;
    case "contour": case "drill": orMore("startDepth"); break;
    case "thread": within("diameter", THREAD_LIMITS.diameter[0], THREAD_LIMITS.diameter[1]); within("pitch", THREAD_LIMITS.pitch[0], THREAD_LIMITS.pitch[1]); orMore("startDepth"); within("looser", THREAD_LIMITS.looser[0], THREAD_LIMITS.looser[1]); break;
    case "chamfer": above("width"); orMore("startDepth"); within("tipClearance", 0, 5); break;
    case "saw": orMore("leave"); break;
    default: return null;
  }
  for (const [key, ok, message] of rules) {
    if ((keys && !keys.includes(key)) || task[key] === undefined) continue;
    const v = num(key);
    if (v === null || !ok(v)) return message;
  }
  // A thread's pitch is under half its width, its hand is one of two, and its drilled hole and passes are a number or none.
  if (task.type === "thread") {
    const [diameter, pitch] = [num("diameter"), num("pitch")];
    if (diameter !== null && pitch !== null && (!keys || keys.includes("diameter") || keys.includes("pitch")) && pitch >= diameter / 2) return "pitch must be less than half the diameter.";
    if ((!keys || keys.includes("hand")) && task.hand !== undefined && task.hand !== "right" && task.hand !== "left") return 'hand must be "right" or "left".';
    if ((!keys || keys.includes("hole")) && task.hole !== undefined && task.hole !== null && !(num("hole") !== null && (num("hole") as number) > 0)) return "hole must be a number greater than 0, or null.";
    for (const key of ["spring", "holesThere"]) if ((!keys || keys.includes(key)) && task[key] !== undefined && typeof task[key] !== "boolean") return `${key} must be true or false.`;
    if ((!keys || keys.includes("passes")) && task.passes !== undefined && task.passes !== null) {
      const n = num("passes");
      if (n === null || !Number.isInteger(n) || n < THREAD_LIMITS.passes[0] || n > THREAD_LIMITS.passes[1]) return `passes must be a whole number from ${THREAD_LIMITS.passes[0]} to ${THREAD_LIMITS.passes[1]}, or null.`;
    }
  }
  // A contour, a drilling or a thread goes right through the stock with no depth; any other depth is a number above 0.
  if ((task.type === "contour" || task.type === "drill" || task.type === "thread") && task.depth !== null && (!keys || keys.includes("depth")) && task.depth !== undefined) {
    const v = num("depth");
    if (v === null || v <= 0) return "depth must be a number greater than 0.";
  }
  // A facing ends no higher than the material above the surface it starts on, unless that height comes from the list.
  if (task.type === "facing" && (!keys || keys.includes("depth") || keys.includes("above") || keys.includes("aboveAuto"))) {
    const depth = num("depth");
    if (task.depth !== undefined && depth === null) return "depth must be a number.";
    if (depth !== null && task.aboveAuto !== true && depth < -(num("above") ?? 0))
      return "depth cannot be higher than the material above the surface (above).";
  }
  // Where a facing's tool stops: one of three, and past the edge by more than 0.
  if (task.type === "facing" && (!keys || keys.includes("stop") || keys.includes("stopPast"))) {
    if (task.stop !== undefined && task.stop !== "inside" && task.stop !== "edge" && task.stop !== "past")
      return 'stop must be "inside", "edge" or "past".';
    const past = num("stopPast") ?? 0;
    if (task.stop === "past" && !(past > 0 && past <= MAX_STOP_PAST))
      return `stopPast must be a number above 0 and at most ${MAX_STOP_PAST} when stop is "past".`;
  }
  return null;
}

/** What is wrong with the settings a drilling has beside its depths and its tool, as a sentence; null when nothing is. */
export function drillSettingsProblem(task: { pause?: unknown; depthOf?: unknown }): string | null {
  const { pause, depthOf } = task;
  if (pause !== undefined && !(typeof pause === "number" && Number.isInteger(pause) && pause >= 0 && pause <= MAX_PECK_PAUSE))
    return `pause must be whole seconds from 0 to ${MAX_PECK_PAUSE}.`;
  if (depthOf !== undefined && depthOf !== "point" && depthOf !== "full_width") return 'depthOf must be "point" or "full_width".';
  return null;
}

/**
 * A drilled hole in section, as the core drills it (`drill` in build/drill.rs):
 * how long the drill's point is, how deep its tip ends, how deep the hole is
 * full width, and how far past the stock's bottom a hole right through goes.
 * `depth` is null for a hole right through the stock; with `fullWidth` it is
 * the depth of the hole at its full width, and the point goes on below.
 */
export function drillSection(
  drill: Tool,
  depth: number | null,
  thickness: number,
  throughCut: number,
  fullWidth = false,
): { point: number; bottom: number; full: number; through: boolean; past: number } {
  const point = drillPoint(drill);
  const through = depth === null;
  // Up to the thousandth the file is written to, as the core has it.
  const bottom = through ? Math.ceil((thickness + throughCut + point) * 1000 - 1e-6) / 1000 : fullWidth ? depth + point : depth;
  return { point, bottom, full: bottom - point, through, past: through ? bottom - thickness : 0 };
}

/**
 * The profile a tool starts on when it is chosen for a use: the first of the
 * tool list's profiles that is for that use and that the tool has a row on
 * for the material. A contour is a full-width cut, so a profile marked as
 * one is for it too. Undefined is the plain row, which is safe for any cut.
 * Never an adaptive profile: this app has no such toolpath.
 */
export function defaultProfile(use: CutUse, tool: Tool, material: Material, lists: ToolLists, project: Project): string | undefined {
  const keys = tool.cutting.filter((c) => c.material === material && c.profile !== undefined && c.profile !== null).map((c) => c.profile as string);
  const known = [...(lists.profiles ?? []), ...(project.profiles ?? [])].map((p) => p.key);
  const ordered = [...new Set([...known.filter((key) => keys.includes(key)), ...keys])];
  // A V-bit or a ball end mill on a contour engraves a line: its profiles are those of carving, and a slot's is not for it.
  const of: CutUse = use === "contour" && isGroover(tool) ? "vcarve" : use;
  return ordered.find((key) => {
    const profile = findProfile(key, lists, project);
    if (isAdaptive(key, profile)) return false;
    if (of === "contour" && profile?.slot === true) return true;
    return USE_WORDS[of].test(`${key} ${profile?.label ?? ""}`.toLowerCase());
  });
}

/** The step with a tool just chosen for it started on the profile for its use, unless the step says already which row the tool runs. */
export function withDefaultProfile(step: Step, toolId: string, use: CutUse, tools: Tool[], lists: ToolLists, project: Project): Step {
  if (step.rowProfiles?.[toolId] !== undefined) return step;
  const tool = resolveTool(toolId, tools, project);
  const key = tool && defaultProfile(use, tool, stepMaterial(step, project), lists, project);
  return key === undefined ? step : { ...step, rowProfiles: { ...(step.rowProfiles ?? {}), [toolId]: key } };
}

/**
 * The drawing with its scale and mirroring worked into the shapes, so that
 * its width and height are the stock's own and a shape's numbers are where it
 * lies on the stock. Older projects scaled and mirrored the drawing as a whole.
 * A model's shapes are in the stock's own millimetres already, as its part is,
 * and are left as they are.
 */
export function normaliseDesign(design: Design): Design {
  if (design.scale === 1 && !design.mirror) return design;
  const { scale, mirror, width } = design;
  const place = (ring: Ring): Ring => {
    const out = ring.map(([x, y]): [number, number] => [(mirror ? width - x : x) * scale, y * scale]);
    // A mirrored ring runs the other way round; put it back.
    return mirror ? out.reverse() : out;
  };
  return {
    ...design,
    width: design.width * scale,
    height: design.height * scale,
    scale: 1,
    mirror: false,
    // A line has no way round to put back: its points stay in their order.
    regions: design.regions.map((r) => (r.feature ? r : { ...r, outer: r.open && mirror ? place(r.outer).reverse() : place(r.outer), holes: r.holes.map(place) })),
  };
}

/**
 * Puts the shapes of another drawing on the stock, beside what is there: in
 * the middle of the stock, which keeps its size. Returns the new shapes' ids.
 */
/**
 * A drawing that takes the place of another, with the parts of the 3D models that lay in that one: they are not of the drawing, and
 * stay where they are, with their shapes and their layers. The shapes get ids above those of the new drawing, and the layers ids
 * above its layers', under them. What the new drawing brings of models' shapes or parts' layers is not taken: it is drawn.
 */
export function withModelsOf(design: Design, before: Design | null): Design {
  const drawn = asDrawn(design);
  if (!before?.models?.length) return drawn;
  const parts = new Set(before.models.map((m) => m.id));
  const shapes = before.regions.filter((r) => r.feature !== undefined && parts.has(r.feature.model));
  const theirs = (before.layers ?? []).filter((l) => l.model !== undefined && parts.has(l.model));
  if (theirs.length === 0 && shapes.length === 0) return { ...drawn, models: before.models };
  const layers = layersOf(drawn);
  let nextLayer = layers.reduce((most, l) => Math.max(most, l.id), -1) + 1;
  const layerIds = new Map(theirs.map((l) => [l.id, nextLayer++]));
  let next = drawn.regions.reduce((most, r) => Math.max(most, r.id), -1) + 1;
  return {
    ...drawn,
    models: before.models,
    layers: [...layers, ...theirs.map((l) => ({ ...l, id: layerIds.get(l.id)! }))],
    // A shape whose layer was not its part's is put on it: a part's shapes are on its layer and nowhere else.
    regions: [
      ...drawn.regions,
      ...shapes.map((r) => {
        const layer = layerIds.get(r.layer ?? 0) ?? layerIds.get(theirs.find((l) => l.model === r.feature!.model)?.id ?? -1);
        const { layer: _was, ...rest } = r;
        return { ...rest, id: next++, ...(layer !== undefined ? { layer } : {}) };
      }),
    ],
  };
}

/** A drawing as one brought in is taken: its shapes drawn, and its layers of drawn shapes, whatever it says. */
export function asDrawn(design: Design): Design {
  const shapes = design.regions.some((r) => r.feature !== undefined);
  const layers = design.layers?.some((l) => l.model !== undefined);
  if (!shapes && !layers) return design;
  return {
    ...design,
    regions: design.regions.map(({ feature: _model, ...r }) => r),
    ...(design.layers ? { layers: design.layers.map(({ model: _part, ...l }) => l) } : {}),
  };
}

export function addDrawing(design: Design, incoming: Design): { design: Design; ids: number[] } {
  // What comes in is drawn: a model's shapes are written by the app, for a part that is placed.
  const added = normaliseDesign(asDrawn(incoming));
  let box = [Infinity, Infinity, -Infinity, -Infinity];
  for (const r of added.regions) for (const [x, y] of r.outer) box = [Math.min(box[0], x), Math.min(box[1], y), Math.max(box[2], x), Math.max(box[3], y)];
  if (added.regions.length === 0) return { design, ids: [] };
  const [w, h] = [box[2] - box[0], box[3] - box[1]];
  // In the middle of the stock, which keeps its size: shapes too large for it reach over its edges.
  const dx = (design.width - w) / 2 - box[0];
  const dy = (design.height - h) / 2 - box[1];
  let next = design.regions.reduce((max, r) => Math.max(max, r.id), -1) + 1;
  const shift = (ring: Ring): Ring => ring.map(([x, y]) => [x + dx, y + dy]);
  const names = design.sourceName.split(", ").filter((n) => n !== "");
  if (!names.includes(added.sourceName)) names.push(added.sourceName);

  // The drawing keeps its layers, which go on top of those there are; one
  // without layers comes in on a layer of its own, named after its file. On
  // a stock with nothing drawn yet it comes in as it is.
  const blank = design.regions.length === 0 && !design.layers?.length;
  const there = blank ? [] : layersOf(design);
  let nextLayer = there.reduce((max, l) => Math.max(max, l.id), -1) + 1;
  const taken = there.map((l) => l.name);
  const stem = added.sourceName.replace(/\.[^.]+$/, "") || "Drawing";
  const theirs: Layer[] = added.layers?.length ? added.layers : blank ? [] : [{ id: 0, name: stem }];
  const layerIds = new Map<number, number>();
  const layers = theirs.map((layer) => {
    const id = blank ? layer.id : nextLayer++;
    layerIds.set(layer.id, id);
    const name = blank ? layer.name : freeName(layer.name, taken);
    taken.push(name);
    return { ...layer, id, name };
  });
  const regions = added.regions.map((r) => {
    const { layer: was, ...rest } = r;
    const layer = layerIds.get(was ?? 0) ?? 0;
    return { ...rest, id: next++, ...(layer !== 0 ? { layer } : {}), outer: shift(r.outer), holes: r.holes.map(shift) };
  });
  const all = [...layers, ...there];
  return {
    design: {
      ...design,
      sourceName: names.join(", "),
      regions: [...design.regions, ...regions],
      ...(all.length > 0 ? { layers: all } : {}),
    },
    ids: regions.map((r) => r.id),
  };
}

/** A stock with nothing drawn on it yet. */
export function emptyDesign(): Design {
  return { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [] };
}

/**
 * The end mill that cuts the plug out when none is chosen for it: the largest
 * of the inlay's end mills whose cutting edges reach through the board, as
 * the core picks it.
 */
export function usualCutOutTool(step: Step, tools: Tool[], project: Project): Tool | undefined {
  const depth = cutOutDepth(step, project);
  if (!isInlay(step.task)) return undefined;
  return step.task.clearingToolIds
    .map((id) => resolveTool(id, tools, project))
    .filter((t): t is Tool => t !== undefined && t.kind === "flat_end")
    .sort((a, b) => b.diameter - a.diameter)
    .find((t) => t.fluteLength === undefined || t.fluteLength >= depth);
}

/**
 * Which end mills shape a flat inlay's corners, as the core picks them: the
 * smallest of all sets the pocket's, and the smallest whose cutting edges
 * reach through the insert board cuts loose inserts out. `cutter` is
 * undefined when none reaches. `mirrored` where it is wider than the
 * smallest: the inserts are then cut face down, with the narrower end mills
 * cutting the end that goes into the pocket. Null for anything else, a plug
 * on a backer included, and for an inlay with no end mill.
 */
export function insertCutter(step: Step, tools: Tool[], project: Project): { smallest: Tool; cutter: Tool | undefined; mirrored: boolean } | null {
  const inlay = step.task;
  if (inlay.type !== "flat" || inlay.insertStyle !== "loose") return null;
  const mills = inlay.clearingToolIds
    .map((id) => resolveTool(id, tools, project))
    .filter((t): t is Tool => t !== undefined && t.kind === "flat_end")
    .sort((a, b) => a.diameter - b.diameter);
  if (mills.length === 0) return null;
  const depth = cutOutDepth(step, project);
  const cutter = mills.find((t) => t.fluteLength === undefined || t.fluteLength >= depth);
  return { smallest: mills[0], cutter, mirrored: cutter !== undefined && cutter.diameter > mills[0].diameter + 1e-9 };
}

/**
 * How deep from their face mirrored inserts are cut to the pocket's corners,
 * as the core works it out: the pocket's depth and the setup's extra, held to
 * what the narrower end mills reach and, with tabs, to the board above them,
 * and never less than the pocket's depth. Null where the inserts are not
 * mirrored.
 */
export function fittedDepth(step: Step, tools: Tool[], project: Project): number | null {
  const found = insertCutter(step, tools, project);
  const inlay = step.task;
  if (!found?.mirrored || !found.cutter || inlay.type !== "flat") return null;
  const setup = stepSetup(step, project);
  const wide = found.cutter.diameter;
  const reach = inlay.clearingToolIds
    .map((id) => resolveTool(id, tools, project))
    .filter((t): t is Tool => t !== undefined && t.kind === "flat_end" && t.diameter < wide - 1e-9)
    .reduce((least, t) => Math.min(least, t.fluteLength ?? Infinity), inlay.insertThickness);
  const room = inlay.tabs ? inlay.insertThickness - tabThicknessOn(setup, inlay.insertThickness) : inlay.insertThickness;
  return Math.max(Math.min(inlay.pocketDepth + setup.insertFitExtra, reach, room), inlay.pocketDepth);
}

/** The tool a step refers to: the current one from the tool list, else the copy kept in the project. */
export function resolveTool(id: string | null, tools: Tool[], project: Project): Tool | undefined {
  if (id === null) return undefined;
  return tools.find((t) => t.id === id) ?? project.tools.find((t) => t.id === id);
}

/** The highest number a tool can go by: the core's own limit. */
export const MAX_TOOL_NUMBER = 999;

/**
 * The number each of the project's tools goes by in every file: those it
 * has already, and for each tool a step uses that has none the lowest free
 * one from `first`, in the order the steps use them. A tool keeps its number
 * while no step uses it, until it is taken off the list; the number of a
 * tool that is nowhere to be found any more is dropped. The same object when
 * nothing changes; undefined when there are none.
 */
export function toolNumbers(project: Project, tools: Tool[], first: number): Record<string, number> | undefined {
  const have = project.toolNumbers ?? {};
  const out: Record<string, number> = {};
  for (const [id, number] of Object.entries(have)) if (resolveTool(id, tools, project)) out[id] = number;
  const taken = new Set(Object.values(out));
  for (const id of project.steps.flatMap(stepToolIds)) {
    if (id in out || !resolveTool(id, tools, project)) continue;
    let number = Math.max(1, first);
    while (taken.has(number)) number++;
    out[id] = number;
    taken.add(number);
  }
  const same = Object.keys(out).length === Object.keys(have).length && Object.entries(out).every(([id, n]) => have[id] === n);
  if (same) return project.toolNumbers;
  return Object.keys(out).length > 0 ? out : undefined;
}

/** The project with a tool moved to a number. The tool that had the number takes the one this tool leaves. */
export function renumberTool(project: Project, id: string, number: number): Project {
  const have = project.toolNumbers ?? {};
  const from = have[id];
  if (from === undefined || from === number || !Number.isInteger(number) || number < 1 || number > MAX_TOOL_NUMBER) return project;
  const out = { ...have, [id]: number };
  const other = Object.keys(have).find((key) => key !== id && have[key] === number);
  if (other !== undefined) out[other] = from;
  return { ...project, toolNumbers: out };
}

/** The project without a tool's number. A tool that a step still uses is given one again. */
export function forgetTool(project: Project, id: string): Project {
  if (!project.toolNumbers || !(id in project.toolNumbers)) return project;
  const { [id]: _gone, ...rest } = project.toolNumbers;
  return { ...project, toolNumbers: Object.keys(rest).length > 0 ? rest : undefined };
}

/** A tool's name with the number it goes by in the project's files, where it has one. */
export function numberedName(tool: Tool, project: Project): string {
  const number = project.toolNumbers?.[tool.id];
  return number === undefined ? tool.name : `T${number} · ${tool.name}`;
}

/**
 * The copies of tools a project should carry: one per tool its steps use or
 * that keeps a number, refreshed from the tool list where the tool still
 * exists there.
 */
export function toolSnapshots(project: Project, tools: Tool[]): Tool[] {
  const ids = new Set([...project.steps.flatMap(stepToolIds), ...Object.keys(project.toolNumbers ?? {})]);
  const out: Tool[] = [];
  for (const id of ids) {
    const tool = resolveTool(id, tools, project);
    if (tool) out.push(tool);
  }
  return out.sort((a, b) => a.id.localeCompare(b.id));
}

/** Whether two lists of tools are the same but for the logs of their rows: what was logged with a tool changes nothing it cuts. */
export function sameToolsButLogs(a: Tool[], b: Tool[]): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  const bare = (list: Tool[]) => JSON.stringify(list.map((t) => ({ ...t, cutting: t.cutting.map(({ log: _, ...c }) => c) })));
  return bare(a) === bare(b);
}

/** Tools the project carries that are not in the tool list (opened from someone else's file). */
export function projectOnlyTools(project: Project, tools: Tool[]): Tool[] {
  return project.tools.filter((p) => !tools.some((t) => t.id === p.id));
}

/** What makes a tool the tool it is, whatever its id: its name, its kind and its measures. */
function toolDetails(tool: Tool): string {
  const { name, kind, diameter, tipDiameter, cornerRadius, tipAngle, fluteLength, shankDiameter, length, flutes, shoulderLength, threadDiameter, pitch, drillDiameter, teethRows, tipFlat, neckDiameter } = tool;
  return JSON.stringify([name, kind, diameter, tipDiameter, cornerRadius, tipAngle, fluteLength, shankDiameter, length, flutes, shoulderLength, threadDiameter, pitch, drillDiameter, teethRows, tipFlat, neckDiameter].map((v) => v ?? null));
}

/**
 * The project with its steps pointed at the tool list's own tools, where a
 * copy it carries under another id is one of them in all but the id: the
 * same name, kind and measures. Such a copy comes from a tool list that was
 * built again, which gives its tools new ids. A copy that matches no tool of
 * the list, or more than one, is left as it is.
 */
export function relinkTools(project: Project, tools: Tool[]): Project {
  const to = new Map<string, string>();
  // Only the copies a step still points at or that keep a number: the others go by themselves.
  const used = new Set([...project.steps.flatMap((step) => [...stepToolIds(step), ...Object.keys(step.rowProfiles ?? {}), ...Object.keys(step.cutOverrides ?? {})]), ...Object.keys(project.toolNumbers ?? {})]);
  for (const copy of projectOnlyTools(project, tools)) {
    if (!used.has(copy.id)) continue;
    const details = toolDetails(copy);
    const matches = tools.filter((t) => toolDetails(t) === details);
    if (matches.length === 1) to.set(copy.id, matches[0].id);
  }
  if (to.size === 0) return project;
  const one = (id: string) => to.get(id) ?? id;
  const many = (ids: string[]) => [...new Set(ids.map(one))];
  const steps = project.steps.map((step): Step => {
    const task = { ...step.task } as Task;
    if ("clearingToolIds" in task) task.clearingToolIds = many(task.clearingToolIds);
    if ("vbitToolId" in task && task.vbitToolId !== null) task.vbitToolId = one(task.vbitToolId);
    if ("toolId" in task && task.toolId !== null) task.toolId = one(task.toolId);
    const out: Step = { ...step, task };
    if (step.cutOutToolId !== undefined) out.cutOutToolId = one(step.cutOutToolId);
    if (step.rowProfiles) out.rowProfiles = Object.fromEntries(Object.entries(step.rowProfiles).map(([id, profile]) => [one(id), profile]));
    if (step.cutOverrides) out.cutOverrides = Object.fromEntries(Object.entries(step.cutOverrides).map(([id, change]) => [one(id), change]));
    return out;
  });
  // The number goes with the tool, unless the list's own has one already.
  let numbers = project.toolNumbers;
  if (numbers) {
    numbers = { ...numbers };
    for (const [from, id] of to) {
      if (!(from in numbers)) continue;
      if (!(id in numbers)) numbers[id] = numbers[from];
      delete numbers[from];
    }
  }
  return { ...project, steps, toolNumbers: numbers };
}

/** Tools offered for a slot: the tool list plus project-only copies, of one kind or of several, by kind and diameter. */
export function toolChoices(kind: ToolKind | ToolKind[], tools: Tool[], project: Project): Tool[] {
  const kinds = Array.isArray(kind) ? kind : [kind];
  return [...tools, ...projectOnlyTools(project, tools)]
    .filter((t) => kinds.includes(t.kind))
    .sort((a, b) => kinds.indexOf(a.kind) - kinds.indexOf(b.kind) || a.diameter - b.diameter || a.name.localeCompare(b.name));
}

/** Whether a tool is one the words typed ask for: each word is somewhere in its name, kind, group, measures or note. */
export function toolMatches(tool: Tool, name: string, query: string): boolean {
  const facts = [name, TOOL_KIND_LABELS[tool.kind], tool.group ?? "", fmt(tool.diameter), `ø${fmt(tool.diameter)}`, tool.tipAngle !== undefined ? `${fmt(tool.tipAngle)}°` : "", tool.note ?? ""];
  const hay = facts.join(" ").toLowerCase().replace(/,/g, ".");
  return query
    .toLowerCase()
    .replace(/,/g, ".")
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => hay.includes(word));
}

/**
 * Which inlay, if any, each region belongs to. A shape is one material, so it
 * belongs to one inlay at most; plain operations use any shapes, also those
 * of an inlay or of each other, and own none.
 */
export function regionOwners(steps: Step[]): Map<number, Step> {
  const owners = new Map<number, Step>();
  for (const step of steps) if (isInlay(step.task)) for (const id of step.regionIds) owners.set(id, step);
  return owners;
}

export interface MergeResult {
  tools: Tool[];
  added: number;
  updated: number;
}

/**
 * Merges imported tools into the list. A tool with the same name as an
 * existing one replaces it and keeps its id, so steps keep pointing at it.
 */
export function mergeTools(current: Tool[], incoming: Tool[]): MergeResult {
  const tools = [...current];
  let added = 0;
  let updated = 0;
  for (const tool of incoming) {
    const index = tools.findIndex((t) => t.name === tool.name);
    if (index >= 0) {
      tools[index] = { ...tool, id: tools[index].id };
      updated++;
    } else {
      const taken = tool.id !== "" && tools.some((t) => t.id === tool.id);
      tools.push({ ...tool, id: tool.id === "" || taken ? newId() : tool.id });
      added++;
    }
  }
  return { tools, added, updated };
}

/** Said on every tool of the starter set, until its owner says otherwise. */
export const STARTER_NOTE = "From the starter set: its cutting settings are a starting point, untested here.";

/**
 * Adds the starter set to a tool list without touching what is there: a tool
 * is added only when the list has none of its name or id, and a material or
 * group only when the list has none of its key. Its profiles are left out:
 * no starter tool has a row on one.
 */
export function addStarter(current: Tool[], lists: ToolLists, starter: { tools: Tool[] } & ToolLists): { tools: Tool[]; lists: ToolLists; added: number } {
  const fresh = starter.tools.filter((tool) => !current.some((t) => t.id === tool.id || t.name === tool.name));
  const missing = <T,>(have: T[] = [], offered: T[] = [], key: (item: T) => string) => offered.filter((item) => !have.some((h) => key(h) === key(item)));
  return {
    tools: [...current, ...fresh.map((tool) => ({ ...tool, note: tool.note ?? STARTER_NOTE }))],
    lists: {
      ...lists,
      materials: [...(lists.materials ?? []), ...missing(lists.materials, starter.materials, (m) => m.key)],
      groups: [...(lists.groups ?? []), ...missing(lists.groups, starter.groups, (g) => g.path)],
    },
    added: fresh.length,
  };
}

export function blankTool(kind: ToolKind): Tool {
  const base = { id: newId(), name: "", kind, cutting: [] };
  switch (kind) {
    case "v_bit":
      return { ...base, diameter: 6, tipDiameter: 0.1, tipAngle: 60, shankDiameter: 6 };
    case "corner_round":
      return { ...base, diameter: 8, tipDiameter: 2, cornerRadius: 3, shankDiameter: 6 };
    case "drill":
      return { ...base, diameter: 3, tipAngle: 118, shankDiameter: 3 };
    case "thread_mill":
      return { ...base, diameter: 2.4, shankDiameter: 4 };
    default:
      return { ...base, diameter: 3.175, shankDiameter: 3.175 };
  }
}

/** A tool's size in a few characters, as its kind is told apart by: Ø6 × 18, 60° Ø12, R1 Ø4, M3×0.5. */
export function toolSize(tool: Tool): string {
  const d = `Ø${fmt(tool.diameter)}`;
  switch (tool.kind) {
    case "v_bit":
      return `${fmt(tool.tipAngle ?? 0)}° ${d}`;
    case "corner_round":
      return `R${fmt(tool.cornerRadius ?? 0)} ${d}`;
    case "ball_end":
      return `${d} ball`;
    case "thread_mill":
      return tool.threadDiameter !== undefined && tool.pitch !== undefined ? `M${fmt(tool.threadDiameter)}×${fmt(tool.pitch)}` : d;
    default:
      return tool.fluteLength !== undefined ? `${d} × ${fmt(tool.fluteLength)}` : d;
  }
}

/** What each kind of tool is called. */
export const TOOL_KIND_LABELS: Record<ToolKind, string> = {
  flat_end: "Flat end mill",
  v_bit: "V-bit",
  corner_round: "Corner-rounding bit",
  ball_end: "Ball end mill",
  drill: "Drill",
  thread_mill: "Thread mill",
};

/** The kinds of tool an operation of this app can cut with (a contour takes a ball end mill, no other operation does). The others are only kept. */
export const CUTTING_KINDS: ToolKind[] = ["flat_end", "v_bit", "corner_round", "ball_end", "drill", "thread_mill"];

/**
 * Merges the materials, profiles and groups of an imported library into the
 * ones held: an entry with the same key (or path) is replaced in its place,
 * a new one goes to the end.
 */
export function mergeLists(current: ToolLists, incoming: ToolLists): ToolLists {
  const merge = <T,>(a: T[] = [], b: T[] = [], key: (item: T) => string): T[] => {
    const out = [...a];
    for (const item of b) {
      const index = out.findIndex((o) => key(o) === key(item));
      if (index >= 0) out[index] = item;
      else out.push(item);
    }
    return out;
  };
  return {
    materials: merge(current.materials, incoming.materials, (m) => m.key),
    profiles: merge(current.profiles, incoming.profiles, (p) => p.key),
    groups: merge(current.groups, incoming.groups, (g) => g.path),
  };
}

/** What a material is called: its name in the Makera apps when the library has one, else its key. */
export function materialLabel(material: Material, lists: ToolLists): string {
  const known = MATERIALS.find((m) => m.value === material);
  if (known) return known.label;
  const info = lists.materials?.find((m) => m.key === material);
  return info?.label ?? info?.cam?.name ?? info?.studio?.[0]?.name ?? material;
}

/** The materials the feeds model knows by their own key, for a material of yours to cut like. */
export const FEED_MATERIALS: { value: Material; label: string }[] = [
  { value: "softwood", label: "Softwood" },
  { value: "hardwood", label: "Hardwood" },
  { value: "plastic", label: "Plastic" },
  { value: "pcb", label: "Laminate (PCB, carbon fibre, Bakelite)" },
  { value: "synthetic_stone", label: "Synthetic stone" },
  { value: "aluminum", label: "Aluminium" },
  { value: "brass", label: "Brass" },
  { value: "copper", label: "Copper" },
  { value: "titanium", label: "Titanium" },
];

/** The key the feeds model is asked about for a material: the one it is said to cut like, else its own. */
export function feedMaterial(material: Material, lists: ToolLists): Material {
  return lists.materials?.find((m) => m.key === material)?.feedsAs ?? material;
}

/** Hardwood and softwood are always there and cannot be renamed or deleted. */
export function isBuiltInMaterial(material: Material): boolean {
  return MATERIALS.some((m) => m.value === material);
}

/** Every material there is to choose from: hardwood and softwood, which are always there, then the tool library's own, in its order. */
export function allMaterials(lists: ToolLists): { value: Material; label: string }[] {
  const own = (lists.materials ?? []).filter((m) => !isBuiltInMaterial(m.key));
  return [...MATERIALS, ...own.map((m) => ({ value: m.key, label: materialLabel(m.key, lists) }))];
}

/** A key for a new material, made from its name: lowercase letters and digits joined by "_", and not one already taken. */
export function materialKey(label: string, taken: Material[]): Material {
  const base =
    label
      .normalize("NFKD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase()
      .replace(/ł/g, "l")
      .replace(/[^a-z0-9]+/g, "_")
      .replace(/^_+|_+$/g, "") || "material";
  let key = base;
  for (let n = 2; taken.includes(key); n++) key = `${base}_${n}`;
  return key;
}

/**
 * A key for a new profile, made from its name: lowercase letters and digits
 * joined by "_", at most 40 characters, and not one already taken. A key that
 * reads as a number or a truth value gets "tp_" in front.
 */
export function profileKey(label: string, taken: string[]): string {
  let base = label
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/ł/g, "l")
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
  if (base === "") base = "profile";
  if (/^[0-9_]+$/.test(base) || ["yes", "no", "on", "off", "y", "n", "true", "false", "null"].includes(base)) base = `tp_${base}`;
  base = base.slice(0, 36).replace(/_+$/, "");
  let key = base;
  for (let n = 2; taken.includes(key); n++) key = `${base}_${n}`;
  return key;
}

/** A profile by its key: the tool library's, else the copy the project carries. */
export function findProfile(key: string, lists: ToolLists, project: Project): Profile | undefined {
  return lists.profiles?.find((p) => p.key === key) ?? project.profiles?.find((p) => p.key === key);
}

/** Whether a profile's rows are for adaptive clearing, which this app has no toolpath for. */
export function isAdaptive(key: string, profile: Profile | undefined): boolean {
  return profile?.adaptive ?? key === "adaptive";
}

/** The copies of profiles a project should carry: one per profile its steps' row choices name. */
export function profileSnapshots(project: Project, lists: ToolLists): Profile[] {
  const keys = new Set(project.steps.flatMap((j) => Object.values(j.rowProfiles ?? {})));
  return [...keys]
    .sort()
    .map((key) => findProfile(key, lists, project))
    .filter((p): p is Profile => p !== undefined);
}

/** A cutting row's material, with its profile when it has one: "Aluminum · Adaptive". */
export function rowLabel(row: Pick<CuttingSettings, "material" | "profile">, lists: ToolLists): string {
  const material = materialLabel(row.material, lists);
  if (row.profile === undefined || row.profile === null) return material;
  return `${material} · ${lists.profiles?.find((p) => p.key === row.profile)?.label ?? row.profile}`;
}

export const MATERIALS: { value: Material; label: string }[] = [
  { value: "hardwood", label: "Hardwood" },
  { value: "softwood", label: "Softwood" },
];

export function describeTool(tool: Tool): string {
  if (tool.kind === "v_bit") {
    const tip = tool.tipDiameter ? `, ${fmt(tool.tipDiameter)} mm tip` : "";
    return `${fmt(tool.tipAngle ?? 0)}° V-bit, Ø${fmt(tool.diameter)} mm${tip}`;
  }
  if (tool.kind === "corner_round") return `Corner-rounding bit, radius ${fmt(tool.cornerRadius ?? 0)} mm, ${fmt(tool.tipDiameter ?? 0)} mm tip`;
  return `${TOOL_KIND_LABELS[tool.kind]}, Ø${fmt(tool.diameter)} mm`;
}

/** Up to 3 decimals, no trailing zeros. */
export function fmt(value: number): string {
  return String(Math.round(value * 1000) / 1000);
}

/**
 * A row's log with its entry `at` corrected in place: what `next` names replaces what the entry had (a key present with the value
 * undefined takes it away), and the rest, the numbers it was cut at among them, stays. The log is the same where `at` is no entry.
 */
export function correctedLog(log: CutResult[], at: number, next: Partial<CutResult>): CutResult[] {
  return log.map((entry, i) => (i === at ? { ...entry, ...next } : entry));
}

/**
 * The result that counts for a cutting row: the newest log entry cut at the
 * row's present numbers (of one date, the one written last). Entries at other
 * numbers, or without numbers, say nothing about the row as it is now, and neither does a run logged without an outcome: it
 * says the files ran, not how the numbers held, and must not hide a failure (the core's `current_result`).
 */
export function currentResult(row: CuttingSettings): CutResult | undefined {
  let best: CutResult | undefined;
  for (const entry of row.log ?? []) {
    const same = atRowNumbers(row, entry.at) && (entry.run === undefined || entry.outcome !== undefined);
    if (same && (best === undefined || entry.date >= best.date)) best = entry;
  }
  return best;
}

/** Whether a log entry was cut at the row's present numbers, whatever the order of their keys. */
export function atRowNumbers(row: CuttingSettings, at: CutResult["at"]): boolean {
  return (
    at !== undefined &&
    at.rpm === row.rpm &&
    at.feed === row.feed &&
    at.plunge === row.plunge &&
    at.stepover === row.stepover &&
    (at.stepoverUnit ?? "mm") === (row.stepoverUnit ?? "mm") &&
    at.stepdown === row.stepdown &&
    at.passes === row.passes
  );
}

/** How a result is shown: its mark, what it is called, and its tone. */
export const OUTCOMES: Record<NonNullable<CutResult["outcome"]>, { mark: string; text: string; tone: string }> = {
  ok: { mark: "✓", text: "ok", tone: "good" },
  provisional: { mark: "○", text: "worked, still to confirm", tone: "warn" },
  failed: { mark: "✕", text: "failed", tone: "danger" },
};

/**
 * For a corner-rounding bit whose radius is not what its body and tip
 * diameters give, what to know: the libraries for other programs are written
 * from the diameters, so in Fusion 360 the radius would be as they give it.
 * Null otherwise.
 */
export function radiusMismatch(tool: Tool): string | null {
  if (tool.kind !== "corner_round" || tool.cornerRadius === undefined) return null;
  const tip = tool.tipDiameter ?? 0;
  const given = Math.round(((tool.diameter - tip) / 2) * 1000) / 1000;
  if (Math.abs(given - tool.cornerRadius) <= 0.005) return null;
  return `The corner radius, ${fmt(tool.cornerRadius)} mm, is not what the body and tip diameters give: (${fmt(tool.diameter)} − ${fmt(tip)}) / 2 = ${fmt(given)} mm. The libraries for other programs are written from the diameters, so in Fusion 360 the radius would be ${fmt(given)} mm.`;
}

/** Today as YYYY-MM-DD, by the clock of this computer. */
export function today(): string {
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}

/** Coatings offered when one is typed; any other text is allowed. */
export const COATINGS = ["AlCrN", "AlTiN", "DLC", "nACo", "TiAlN", "TiB2", "TiCN", "TiN", "TiSiN", "ZrN", "uncoated"];

/** The name the Makera apps show: the name with its coating after it, unless there is none, it is "uncoated", or the name already ends with it. */
export function displayName(name: string, coating: string | undefined): string {
  if (!coating || coating === "uncoated") return name;
  const [n, c] = [name.toLowerCase(), coating.toLowerCase()];
  return n === c || n.endsWith(` ${c}`) ? name : `${name} ${coating}`;
}

type RowRef = { material: Material; profile?: string };
const APP_LABELS = { cam: "Makera CAM", studio: "Makera Studio" } as const;
const appsOf = (tool: Tool) => (["cam", "studio"] as const).filter((app) => (tool.apps ?? ["cam", "studio"]).includes(app));
const recordsIn = (info: MaterialInfo | undefined, app: "cam" | "studio") => (app === "cam" ? (info?.cam ? 1 : 0) : (info?.studio?.length ?? 0));
/** Whether any material is tied to a material of a Makera app: without that, nothing here says where a row lands. */
const mapped = (lists: ToolLists) => (lists.materials ?? []).some((m) => m.cam !== undefined || (m.studio?.length ?? 0) > 0);

/**
 * The row of each material that the Makera apps get, which keep one per
 * material: its plain row, else its first profile row.
 */
function effectiveRows(rows: RowRef[]): Map<Material, string | undefined> {
  const out = new Map<Material, string | undefined>();
  for (const row of rows) if (!out.has(row.material) || row.profile === undefined) out.set(row.material, row.profile);
  return out;
}

/**
 * Where a cutting row lands when the tool list is written for other programs,
 * as the tooling library does it: "CAM · Studio (4 materials)", "Studio
 * only", "Fusion 360 only". A profile row reaches the Makera apps only when
 * its material has no plain row. Null when no material is tied to a Makera
 * material, which a list gets from the starter set or an imported tool file.
 */
export function goesTo(tool: Tool, row: RowRef, lists: ToolLists): string | null {
  if (!mapped(lists)) return null;
  const info = lists.materials?.find((m) => m.key === row.material);
  const apps = appsOf(tool).filter((app) => recordsIn(info, app) > 0);
  if (row.profile !== undefined) {
    return effectiveRows(tool.cutting).get(row.material) === row.profile && apps.length > 0 ? `Fusion 360; ${apps.map((app) => APP_LABELS[app]).join(" and ")} as a fallback ▲` : "Fusion 360 only";
  }
  const n = info?.studio?.length ?? 0;
  const count = apps.includes("studio") && n > 1 ? ` (${n} materials)` : "";
  if (apps.length === 0) return "neither Makera app";
  if (apps.length === 1) return `${apps[0] === "cam" ? "CAM" : "Studio"} only${count}`;
  return `CAM · Studio${count}`;
}

/** What to know about where a tool's rows land in the Makera apps: a material an app does not have, and a profile row an app gets for want of a plain one. */
export function makeraWarnings(tool: Tool, lists: ToolLists): string[] {
  if (!mapped(lists)) return [];
  const out: string[] = [];
  const apps = appsOf(tool);
  for (const [material, profile] of effectiveRows(tool.cutting)) {
    const info = lists.materials?.find((m) => m.key === material);
    const label = materialLabel(material, lists);
    if (apps.length > 0 && apps.every((app) => recordsIn(info, app) === 0)) {
      out.push(`${label} goes to neither Makera library: they have no ${label.toLowerCase()} material.`);
      continue;
    }
    for (const app of apps) {
      if (recordsIn(info, app) > 0) {
        if (profile !== undefined) {
          const name = lists.profiles?.find((p) => p.key === profile)?.label ?? profile;
          out.push(`${APP_LABELS[app]} gets the ${name} row for ${label.toLowerCase()}, which has no plain row: it may be run as a full slot.`);
        }
        continue;
      }
      const other = apps.find((a) => a !== app && recordsIn(info, a) > 0);
      if (other) out.push(`${label} goes to ${APP_LABELS[other]} only: ${APP_LABELS[app]} has no ${label.toLowerCase()} material.`);
    }
  }
  return [...new Set(out)];
}

/**
 * What a part of a step is called. An inlay has a pocket and a second part: a
 * plug for a V-carve inlay, an insert for a flat one. A plain operation has
 * one part, named after what it does.
 */
export function partName(part: Part, step: Step): string {
  const inlay = step.task;
  if (!isInlay(inlay)) return STEP_LABELS[inlay.type].toLowerCase();
  return part === "pocket" ? "pocket" : inlay.type === "vcarve" || inlay.insertStyle === "backer" ? "plug" : "insert";
}

/** The parts a step has a file for. */
export function partsOf(step: Step): Part[] {
  return isInlay(step.task) ? ["pocket", "plug"] : ["pocket"];
}

/** Where a facing's tool stops, for its line in the list: nothing while it stops on the edge, as it does unless told. */
function facingStopSummary(task: FacingOp, whole: boolean): string {
  if (task.stop === "inside") return whole ? ", inside the edges" : ", inside the area";
  if (task.stop === "past") return `, ${fmt(task.stopPast ?? 0)} mm past the edge`;
  return "";
}

/** What a pocket that clears only what is left adds to its line. */
const REST_SUFFIX = " · only what is left";

/** A step in a line, for the list: what it is, how deep, and on how many shapes. */
export function stepSummary(step: Step, design: Design | null = null, side?: Pick<StepSide, "up" | "face"> & Partial<Pick<StepSide, "rotation" | "moves">>): string {
  const shapes = `${step.regionIds.length} shape${step.regionIds.length === 1 ? "" : "s"}`;
  const inlay = step.task;
  // Finishing is always tied to the model, and has numbers of its own.
  if (inlay.type === "finish") return `${STEP_LABELS.finish}, ridges ${fmt(inlay.ridge)} mm, along ${inlay.along.toUpperCase()}${inlay.everything ? ", flats and walls too" : ""}, ${shapes}`;
  // Tied to the model: its numbers are not used, and its heights are the shapes'.
  if (tieOf(step)) {
    const what = inlay.type === "drill" || inlay.type === "thread" ? `${step.regionIds.length} hole${step.regionIds.length === 1 ? "" : "s"}` : shapes;
    const toModel = inlay.type === "pocket" ? toModelOf(step) : undefined;
    return `${inlay.type === "chamfer" ? "Chamfer or rounded edge" : inlay.type === "thread" ? `Thread ${threadName(inlay.diameter, inlay.pitch)}${inlay.hand === "left" ? " left hand" : ""}` : STEP_LABELS[inlay.type]}, ${toModel ? downToPartWords(toModel) : "depths from the part"}, ${what}${inlay.type === "pocket" && inlay.rest ? REST_SUFFIX : ""}`;
  }
  switch (inlay.type) {
    case "vcarve":
      return `V-carve inlay${inlay.startDepth ? ` ${fmt(inlay.startDepth)} mm down` : ""}, ${shapes}`;
    case "flat":
      return `Flat inlay${inlay.startDepth ? ` ${fmt(inlay.startDepth)} mm down` : ""}, ${shapes}`;
    case "pocket":
      return `Pocket ${fmt(inlay.depth)} mm deep${inlay.startDepth ? ` from ${fmt(inlay.startDepth)} mm` : ""}, ${shapes}${inlay.rest ? REST_SUFFIX : ""}`;
    case "facing":
      return `Facing${inlay.startDepth ? ` from ${fmt(inlay.startDepth)} mm` : ""}${facingStopSummary(inlay, step.regionIds.length === 0)}, ${step.regionIds.length === 0 ? "the whole stock" : `over ${shapes}`}`;
    case "contour":
      // With an open line among its shapes a contour runs on the line, whatever side it keeps.
      return `Contour ${inlay.side === "on" || (design !== null && linesOf(design, step.regionIds).length > 0) ? "on the line" : inlay.side}, ${inlay.depth === null ? "through" : `${fmt(inlay.depth)} mm deep`}${inlay.startDepth ? ` from ${fmt(inlay.startDepth)} mm` : ""}, ${shapes}`;
    case "chamfer":
      return `Chamfer or rounded edge${inlay.startDepth ? ` ${fmt(inlay.startDepth)} mm down` : ""}, ${shapes}`;
    case "thread":
      return threadSummary(inlay, step.regionIds.length);
    case "drill":
      return `Drilling ${inlay.depth === null ? "through" : `${fmt(inlay.depth)} mm deep`}${inlay.startDepth ? ` from ${fmt(inlay.startDepth)} mm` : ""}, ${step.regionIds.length} hole${step.regionIds.length === 1 ? "" : "s"}`;
    case "glue":
    case "saw":
      return "By hand, no file";
    case "turn":
      return turnLine(inlay, side, step.suppressed === true);
    case "lathe":
      if (!inlay.faces) return STEP_LABELS[inlay.type];
      return inlay.faces.picked.length === 0 ? "No faces picked" : `${inlay.faces.picked.length} face${inlay.faces.picked.length === 1 ? "" : "s"}`;
    case "part_off":
      return STEP_LABELS[inlay.type];
    case "grooves":
      return inlay.picked.length === 0 ? "No grooves picked" : `${inlay.picked.length} groove${inlay.picked.length === 1 ? "" : "s"}`;
    case "bar_thread":
      if (inlay.drawn !== undefined) return "The thread on the part";
      return inlay.from === undefined || inlay.to === undefined ? "No peg picked" : `${threadName(inlay.diameter, inlay.pitch)}, ${fmt(inlay.from)} to ${fmt(inlay.to)} mm`;
  }
}

/**
 * A new step of a type on the shapes selected, as the panel makes it before its tools are chosen: open lines go into a contour
 * only; a part's shapes tie it to the model; a part's shapes with drawn ones, or in an inlay, are refused. A Pocket takes the
 * levels selected of a part's outline, `levels`; any other step takes the part whole. An inlay's colour stands out from `stock`.
 * A Facing goes down to the top of the part in its area, in stock `thickness` mm thick as the material lies where it goes (`lie`).
 */
export function newStepOn(type: StepType, selection: number[], design: Design, existing: Step[], setup: Setup, thickness: number, levels: Levels = {}, stock: string = DEFAULT_STOCK_COLOR, lie: Rot | null = null): Chosen {
  const chosen = withShapesChosen(newStep(type, shapesFor(design, type, selection), existing, setup, stock), design);
  if ("refused" in chosen) return chosen;
  return { step: chosen.step.task.type === "pocket" ? withLevels(chosen.step, levels) : withDepthToPart(chosen.step, design, thickness, lie) };
}
