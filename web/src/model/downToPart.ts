// A Pocket on a part's outline that clears "down to the part" (`fromModel.toModel`): the choice of it on the panel, its three
// numbers, what they come to in a line, and what is wrong with them. Free of the window and the core, so that it can be tested.

import type { Design, DesignRegion, Material, ShapeCut, Step, Tool, ToModel } from "../core/types";
import { cutRow, fmt } from "../state/model";
import { isSlope } from "./features";
import { downToPartShapes, tieOf, withTie } from "./tie";
import type { OpenStep } from "./tiedLook";

/** The most material that may be left on the part, mm: `ToModel.allowance`. */
export const MOST_ALLOWANCE = 10;
/** The deepest "No deeper than" may be, mm: `ToModel.deepest`. */
export const MOST_DEEPEST = 100000;
/** The deepest "Start at" may be, mm: the file's limit, as for `deepest`. */
export const MOST_START = 100000;

/** The numbers of a pocket that clears down to the part. */
export type ToModelKey = keyof ToModel;

/** The pocket's way of clearing, as the panel's two choices have it. */
export type Clears = "levels" | "part";

/** How the step clears its outline: down to the part, or its flat levels. */
export const clearsOf = (step: Pick<Step, "task">): Clears => (tieOf(step)?.toModel !== undefined ? "part" : "levels");

/** The numbers of a step that clears down to the part, or undefined for one that does not. */
export const toModelOf = (step: Pick<Step, "task">): ToModel | undefined => tieOf(step)?.toModel;

/**
 * Whether the choice of "Down to the part" is offered: a Pocket tied to a part, with shapes, every one of them a part's outline or
 * one of its slopes (`downToPartShapes`). The core refuses it on any other shape.
 */
export function offersDownToPart(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined): boolean {
  if (step.task.type !== "pocket" || tieOf(step) === undefined) return false;
  return downToPartShapes(step, design);
}

/** Whether the step holds a slope of a part (a shape of kind `surface`): then it is cut down to the part only. */
export function holdsSlope(step: Pick<Step, "regionIds">, design: Design | null | undefined): boolean {
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  return step.regionIds.some((id) => isSlope(regions.get(id)?.feature));
}

/** What the panel says under the choice while it holds a slope, "Its flat levels" being greyed. */
export const SLOPE_DOWN_ONLY = "A slope is cut down to the part only.";

/**
 * The line under the three numbers of a pocket down to the part that holds slopes and not the outline of their part: it clears only
 * over them and beside them, up to the width of its widest end mill. "Held to 2 slopes: cut over them and up to the bit's width
 * beside." Null where it holds none, or the outline of each of their parts, whose file it is then. Lost slopes are not counted.
 */
export function heldToLine(step: Pick<Step, "regionIds">, design: Design | null | undefined): string | null {
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  const features = step.regionIds.map((id) => regions.get(id)?.feature).filter((f) => f !== undefined && !f.lost);
  const outlines = new Set(features.filter((f) => f!.kind === "outline").map((f) => f!.model));
  const held = features.filter((f) => isSlope(f) && !outlines.has(f!.model)).length;
  if (held === 0) return null;
  return held === 1 ? "Held to 1 slope: cut over it and up to the bit's width beside." : `Held to ${held} slopes: cut over them and up to the bit's width beside.`;
}

/**
 * The step with its way of clearing chosen. "Down to the part" is `toModel: {}`, or the numbers it had; "Its flat levels" takes
 * `toModel` away and keeps nothing of it. `leave`, `levels` and `depths` are left as they are in both, so that going back finds them.
 */
export function withClears(step: Step, clears: Clears): Step {
  const tie = tieOf(step);
  if (!tie || step.task.type !== "pocket" || clearsOf(step) === clears) return step;
  if (clears === "part") return withTie(step, { ...tie, toModel: {} });
  const { toModel: _gone, ...rest } = tie;
  return withTie(step, rest);
}

/**
 * The step with one of the numbers of its "down to the part" set. What is none, 0 for the allowance and the start and empty for
 * any, is left out of the file. A number outside the file's limits, or a "No deeper than" that is not more than "Start at", is
 * not written: the step comes back as it was. A step that does not clear down to the part is returned as it is.
 */
export function withToModelNumber(step: Step, key: ToModelKey, value: number | undefined): Step {
  const tie = tieOf(step);
  const was = tie?.toModel;
  if (!tie || !was) return step;
  const next: ToModel = { ...was };
  if (value === undefined || (value === 0 && key !== "deepest") || Number.isNaN(value)) delete next[key];
  else if (!inLimits(key, value)) return step;
  else next[key] = value;
  if (key === "deepest" && next.deepest !== undefined && next.deepest <= (next.start ?? 0)) return step;
  if (sameNumbers(was, next)) return step;
  return withTie(step, { ...tie, toModel: next });
}

function inLimits(key: ToModelKey, value: number): boolean {
  if (!Number.isFinite(value)) return false;
  if (key === "allowance") return value >= 0 && value <= MOST_ALLOWANCE;
  if (key === "start") return value >= 0 && value <= MOST_START;
  return value > 0 && value <= MOST_DEEPEST;
}

const sameNumbers = (a: ToModel, b: ToModel) => a.allowance === b.allowance && a.start === b.start && a.deepest === b.deepest;

/** The least "No deeper than" may be typed, mm: the field takes more than "Start at", to the thousandth the page keeps. */
export const leastDeepest = (toModel: ToModel | undefined): number => (toModel?.start ?? 0) + 0.001;

/** What is wrong with the numbers, in a few words, or null: "No deeper than" not more than "Start at". */
export function toModelProblem(toModel: ToModel | undefined): string | null {
  if (toModel?.start !== undefined && toModel.start > MOST_START) return `Down to the part: "Start at" is from 0 to ${MOST_START} mm.`;
  if (toModel?.deepest === undefined) return null;
  return toModel.deepest > (toModel.start ?? 0) ? null : `Down to the part: "No deeper than" must be more than "Start at" (${fmt(toModel.start ?? 0)} mm).`;
}

/** What is said of a pocket down to the part that holds shapes it cannot: other than a part's outline and its slopes. */
export const DOWN_TO_PART_ONLY = "Down to the part is for a part's outline and its slopes only: take it away, or take the other shapes out.";

/** The shapes of a drawing, as the helpers below read them. */
type Regions = { readonly regions: readonly DesignRegion[] } | null | undefined;

/**
 * Whether the slopes a step does not hold give way to what is under them (`givesWay`): it is a pocket on its flat levels, not down to
 * the part, that holds anything but slopes. A click on a slope then does what it did before slopes were found.
 */
export function slopesYield(step: Pick<Step, "task" | "regionIds">, design: Regions): boolean {
  if (step.task.type !== "pocket" || clearsOf(step) === "part") return false;
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  return step.regionIds.some((id) => !isSlope(regions.get(id)?.feature));
}

/** The open step as `givesWay` reads it, or undefined for none. */
export function openStep(step: Pick<Step, "task" | "regionIds"> | undefined, design: Regions): OpenStep | undefined {
  return step && { type: step.task.type, regionIds: step.regionIds, onLevels: slopesYield(step, design) };
}

/**
 * By shape id, whether a slope the step does not hold is lit in 3D as cut all the same: the step is a pocket down to the part that holds
 * the slope's part's outline, and so clears the whole part, its slopes too. Levels picked for the outline before are kept and not used
 * down to the part, as the core has it, so they change nothing here.
 */
export function clearedWhole(step: Pick<Step, "task" | "regionIds"> | undefined, design: Regions): (shape: number) => boolean {
  if (!step || step.task.type !== "pocket" || clearsOf(step) !== "part") return () => false;
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  const whole = new Set(
    step.regionIds.flatMap((id) => {
      const f = regions.get(id)?.feature;
      return f?.kind === "outline" && !f.lost ? [f.model] : [];
    }),
  );
  return (shape) => {
    const f = regions.get(shape)?.feature;
    return isSlope(f) && !f!.lost && whole.has(f!.model);
  };
}

/** What keeps a step that clears down to the part from being cut, in a line, or null. For `missingFor`. */
export function downToPartProblem(step: Step, design: Design | null | undefined): string | null {
  if (clearsOf(step) !== "part") return step.task.type === "pocket" && holdsSlope(step, design) ? SLOPE_DOWN_ONLY : null;
  if (design && step.task.type === "pocket" && !offersDownToPart(step, design) && step.regionIds.length > 0)
    return DOWN_TO_PART_ONLY;
  return toModelProblem(toModelOf(step));
}

/** The words a step's line in the list gives of clearing down to the part: "down to the part, 0.3 mm left". */
export function downToPartWords(toModel: ToModel): string {
  return `down to the part${toModel.allowance ? `, ${fmt(toModel.allowance)} mm left` : ""}`;
}

/** The first end mill of the step and how it steps down, as the page knows them without building. */
export interface Bit {
  diameter: number;
  /** The most it goes down at a time, mm: the step's own, else the tool's row for the material. Missing where none is known. */
  stepdown?: number;
}

/** The first of the step's end mills, with its stepdown as the step's own numbers and the tool's row give it. Null where the step has none, or its tool is not at hand. */
export function firstBit(step: Step, tool: Tool | undefined, material: Material): Bit | null {
  if (step.task.type !== "pocket" || !tool || !(tool.diameter > 0)) return null;
  const stepdown = step.cutOverrides?.[tool.id]?.stepdown ?? cutRow(tool, material, step.rowProfiles?.[tool.id])?.stepdown;
  return { diameter: tool.diameter, ...(stepdown !== undefined && stepdown > 0 ? { stepdown } : {}) };
}

/**
 * The one line under the three numbers: where the levels run, from the outline's row the core gives, and the bit. "From 0 to 12 mm.
 * 3 mm bit, steps down of 1.5 mm at most." How many levels there are is left out: it hangs on the part's flat heights and its slopes,
 * which only the core, with the part, knows. Null where there is nothing to say.
 */
export function levelsLine(cuts: readonly ShapeCut[] | null, bit: Bit | null): string | null {
  const rows = (cuts ?? []).filter((cut) => cut.nothingToCut === undefined);
  const ends = rows.map((cut) => cut.end ?? cut.depth).filter((end): end is number => end !== null && end !== undefined);
  const range = rows.length > 0 && ends.length > 0 ? `From ${fmt(Math.min(...rows.map((cut) => cut.start)))} to ${fmt(Math.max(...ends))} mm.` : null;
  const tool = bit ? `${fmt(bit.diameter)} mm bit${bit.stepdown !== undefined ? `, steps down of ${fmt(bit.stepdown)} mm at most` : ""}.` : null;
  return [range, tool].filter(Boolean).join(" ") || null;
}
