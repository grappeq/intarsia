import type { Step, TimelineStep } from "../core/types";

/** The core's rule for a step that cuts mostly air: at least 5 minutes of its cutting, and at least 60 % of it. */
export const AIR_MINUTES = 5;
export const AIR_SHARE = 0.6;

/** Whether a step's cutting runs so much in the air that the list says so. Without both numbers (an older core), it does not. */
export function airHeavy(feedMinutes: number | undefined, airMinutes: number | undefined): boolean {
  if (typeof feedMinutes !== "number" || typeof airMinutes !== "number") return false;
  return airMinutes >= AIR_MINUTES && airMinutes >= AIR_SHARE * feedMinutes;
}

/** A mark on a line of the list: a few words, and the sentence behind them. */
export interface RowMark {
  text: string;
  title: string;
}

const minutes = (n: number) => String(Math.round(n));

/** "9 of 10 min in the air" on a step that carries the air warning; the core's sentence is its title. */
export function airMark(step: Pick<TimelineStep, "feedMinutes" | "airMinutes" | "warnings">): RowMark | null {
  if (!airHeavy(step.feedMinutes, step.airMinutes)) return null;
  // The core's sentence: at a slant and on a round bar it says there is no material, not that it is gone.
  const said = step.warnings.find((w) => w.includes("where the material is gone already") || w.includes("where there is no material"));
  return { text: `${minutes(step.airMinutes!)} of ${minutes(step.feedMinutes!)} min in the air`, title: said ?? "Most of its cutting runs where the material is gone already." };
}

/** A name as the mark says it: cut at about 24 characters, with an ellipsis. */
const cut = (name: string) => (name.length > 24 ? `${name.slice(0, 23).trimEnd()}…` : name);

/** `worked out without "Pocket 6 mm"` on a pocket that clears only what is left, for the steps above it that could not be made: the first name, and a count of the others. */
export function restMark(step: Pick<TimelineStep, "restWithout" | "warnings">, steps: readonly Pick<Step, "id" | "name">[]): RowMark | null {
  const found = (step.restWithout ?? []).map((id) => steps.findIndex((s) => s.id === id)).filter((at) => at >= 0).sort((a, b) => a - b).map((at) => steps[at].name);
  if (found.length === 0) return null;
  const said = step.warnings.find((w) => w.includes("worked out without"));
  const title = said ?? `${found.map((n) => `"${n}"`).join(", ")} could not be made, so what is left to clear is worked out without ${found.length === 1 ? "it" : "them"}.`;
  return { text: `worked out without "${cut(found[0])}"${found.length > 1 ? ` +${found.length - 1}` : ""}`, title };
}

/** The marks of a step of the list: the air, and what it was worked out without. */
export function rowMarks(step: TimelineStep, steps: readonly Pick<Step, "id" | "name">[]): RowMark[] {
  return [airMark(step), restMark(step, steps)].filter((m): m is RowMark => m !== null);
}

/** What ticking "Only what is left" changes in a pocket: on is true, off takes the setting away. */
export const restPatch = (checked: boolean): { rest: true | undefined } => ({ rest: checked ? true : undefined });
