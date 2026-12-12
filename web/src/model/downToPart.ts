// A Pocket on a part's outline that clears "down to the part" (`fromModel.toModel`): the choice of it on the panel, its three
// numbers, what they come to in a line, and what is wrong with them. Free of the window and the core, so that it can be tested.

import type { Design, Material, ShapeCut, Step, Tool, ToModel } from "../core/types";
import { cutRow, fmt } from "../state/model";
import { tieOf, withTie } from "./tie";

/** The most material that may be left on the part, mm: `ToModel.allowance`. */
export const MOST_ALLOWANCE = 10;
/** The deepest "No deeper than" may be, mm: `ToModel.deepest`. */
export const MOST_DEEPEST = 100000;
/** The deepest "Start at" may be, mm: the file's limit, as for `deepest`. */
export const MOST_START = 100000;

/** What the core says of a pocket down to the part that also clears only what is left. */
export const REST_NOT_YET = "Only what is left is not yet for a pocket down to the part: take the tick off.";

/** The numbers of a pocket that clears down to the part. */
export type ToModelKey = keyof ToModel;

/** The pocket's way of clearing, as the panel's two choices have it. */
export type Clears = "levels" | "part";

/** How the step clears its outline: down to the part, or its flat levels. */
export const clearsOf = (step: Pick<Step, "task">): Clears => (tieOf(step)?.toModel !== undefined ? "part" : "levels");

/** The numbers of a step that clears down to the part, or undefined for one that does not. */
export const toModelOf = (step: Pick<Step, "task">): ToModel | undefined => tieOf(step)?.toModel;

/**
 * Whether the choice of "Down to the part" is offered: a Pocket tied to a part, with shapes, every one of them a part's outline.
 * The core refuses it on any other shape.
 */
export function offersDownToPart(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined): boolean {
  if (step.task.type !== "pocket" || tieOf(step) === undefined || step.regionIds.length === 0) return false;
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  return step.regionIds.every((id) => regions.get(id)?.feature?.kind === "outline");
}

/**
 * The step with its way of clearing chosen. "Down to the part" is `toModel: {}`, or the numbers it had; "Its flat levels" takes
 * `toModel` away and keeps nothing of it. `leave`, `levels` and `depths` are left as they are in both, so that going back finds them.
 */
export function withClears(step: Step, clears: Clears): Step {
  const tie = tieOf(step);
  if (!tie || step.task.type !== "pocket" || clearsOf(step) === clears) return step;
  // "Only what is left" is not for such a pocket yet: choosing it takes the tick off, in the same edit.
  if (clears === "part") {
    const { rest: _rest, ...task } = step.task as typeof step.task & { rest?: boolean };
    return withTie({ ...step, task: task as Step["task"] }, { ...tie, toModel: {} });
  }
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

/** What keeps a step that clears down to the part from being cut, in a line, or null. For `missingFor`. */
export function downToPartProblem(step: Step, design: Design | null | undefined): string | null {
  if (clearsOf(step) !== "part") return null;
  if (design && step.task.type === "pocket" && !offersDownToPart(step, design) && step.regionIds.length > 0)
    return "Down to the part is for a part's outline only: take it away, or take the other shapes out.";
  if (step.task.type === "pocket" && step.task.rest === true) return REST_NOT_YET;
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
