// What the stock, step by step, finds of a V-carve plug beside its Fit card. The fit is of the pocket and the plug each cut alone on
// fresh material; the list's glue-up lowers the plug onto the stock as the earlier steps leave it, where something may hold it up.
// Free of the window: the Fit card and an agent's `step_build` both ask here.

import type { Project } from "../core/types";
import { fmt, isSuppressed } from "./model";
import type { Timeline } from "./store";

/** What is off by less than this is as designed, mm: the step list says the same. */
const AS_DESIGNED = 0.02;

export interface FitInList {
  /** How much higher than designed the plug rests in the list, mm; lower where negative. */
  proud: number;
  line: string;
}

/**
 * Null where the list's glue-up of this inlay rests it as designed, or where the list says nothing of it: not worked out for the
 * project the fit was made from, or no glue-up of it that went.
 */
export function fitInList(timeline: Pick<Timeline, "project" | "result"> | null, project: Project, stepId: string): FitInList | null {
  const result = timeline?.project === project ? timeline.result : null;
  if (!result) return null;
  const glues = new Set(project.steps.filter((s) => s.task.type === "glue" && s.task.inlayId === stepId).map((s) => s.id));
  const seat = result.steps.find((s) => glues.has(s.stepId) && !s.suppressed && s.seat)?.seat;
  if (!seat || Math.abs(seat.proud) < AS_DESIGNED) return null;
  const by = fmt(Math.round(Math.abs(seat.proud) * 100) / 100);
  return {
    proud: seat.proud,
    line: `Stock, step by step: glued into the stock as the steps before leave it, the plug rests ${by} mm ${seat.proud > 0 ? "higher" : "lower"} than designed.`,
  };
}

/**
 * Whether the fit is all that is known of how the plug sits and may not be all of it: the list is not worked out for the project the
 * fit was made from, and a step that counts stands before the inlay's glue-up (before the inlay, where it has none), which may leave
 * something on the stock that holds the plug up. The verdict is then said to be of the parts cut alone.
 */
export function fitAloneOnly(timeline: Pick<Timeline, "project" | "result"> | null, project: Project, stepId: string): boolean {
  if (timeline?.project === project && timeline.result) return false;
  const glue = project.steps.findIndex((s) => s.task.type === "glue" && s.task.inlayId === stepId);
  const at = glue >= 0 ? glue : project.steps.findIndex((s) => s.id === stepId);
  return project.steps.slice(0, Math.max(at, 0)).some((s) => s.id !== stepId && !isSuppressed(s, project.steps));
}

/**
 * The card's verdict: beside the list's line it is said to be of the parts cut alone, and is not marked as a clean pass; where the
 * list is not known and may differ (`alone`), it is said to be of the parts cut alone.
 */
export function fitVerdict(verdict: string, good: boolean, list: FitInList | null, alone = false): { text: string; className: string } {
  const text = list || alone ? `Cut alone: ${verdict.replace(/^./, (c) => c.toLowerCase())}` : verdict;
  return { text, className: list ? (good ? "" : "warn") : good ? "ok" : "warn" };
}

/** A row of the card's numbers, which are of the parts cut alone: said so beside the list's line, which says otherwise. */
export const fitRow = (text: string, list: FitInList | null): string => (list ? `cut alone, ${text}` : text);
