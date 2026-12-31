// What the stock, step by step, finds of a step's file. A file's own build simulates it alone; the list simulates it on the stock as
// the earlier steps left it (a glued insert standing proud, say), so it can find a move through material that the file alone has not.
// Free of the window: the file's card and an agent's `step_build` both ask here.

import { cleanStatus, fileChecks } from "../components/fileStatus";
import { checkCount, lessSaidByTheList } from "../components/noteKinds";
import type { Part, Project, SimProblem } from "../core/types";
import { isSuppressed } from "./model";
import type { Timeline } from "./store";

/** Unknown where the stock is not worked out for the project the file was built from. */
export type ListSays = { known: false } | { known: true; problems: SimProblem[]; errors: string[]; checks: string[] };

/** The card's words for what the list says not to run, of `where`. */
export const listHeading = (where: string) => `Stock, step by step finds problems in ${where}. Do not run this file`;

/** What heads the card's alert. */
export const LIST_HEADING = `${listHeading("this step")}.`;

/** What the list says of the file of `part` of a step, built from `project`. */
export function listSays(timeline: Pick<Timeline, "project" | "result"> | null, project: Project, stepId: string, part: Part): ListSays {
  const result = timeline?.project === project ? timeline.result : null;
  if (!result) return { known: false };
  if (part === "plug") {
    // A plug is cut from a board of its own.
    const plug = result.parts.find((p) => p.stepId === stepId);
    return plug ? { known: true, problems: plug.problems, errors: plug.errors, checks: plug.checks ?? [] } : { known: false };
  }
  const step = result.steps.find((s) => s.stepId === stepId);
  if (!step || step.suppressed) return { known: false };
  // All of its warnings: what the stock knows of how the step goes on it (the tool deep in material at once, say) is not in the file's own.
  return { known: true, problems: step.problems, errors: step.errors, checks: step.warnings };
}

const sentence = (text: string) => text.replace(/^./, (c) => c.toUpperCase());

/** What the card's alert lists, where the list has errors, or problems the file's own build (`own`) does not have; else null. */
export function listFindings(says: ListSays, own: readonly SimProblem[]): string[] | null {
  if (!says.known) return null;
  const count = (problems: readonly SimProblem[], message: string) => problems.filter((p) => p.message === message).length;
  const more = says.problems.some((p) => count(says.problems, p.message) > count(own, p.message));
  if (!more && says.errors.length === 0) return null;
  const rapid = says.problems.filter((p) => p.kind === "rapid").length;
  // No line numbers: the list's are of the file it runs the step in, not of this one.
  return [
    ...new Set([
      ...(rapid > 0 ? [`${rapid} rapid move${rapid === 1 ? "" : "s"} through material`] : []),
      ...says.problems.filter((p) => p.kind !== "rapid").map((p) => sentence(p.message)),
      ...says.errors,
    ]),
  ];
}

/**
 * What is said of a file that was itself shown on the stock as the list has it (`fromList`) while the stock, step by step, is not
 * worked out for the project: the list's findings are the file's own, so nothing of it was told alone.
 */
export const saysOfFile = (says: ListSays, own: { fromList?: boolean; problems: readonly SimProblem[] }): ListSays =>
  !says.known && own.fromList ? { known: true, problems: [...own.problems], errors: [], checks: [] } : says;

/** The checks of a file's own simulation with those the list finds; `fileChecks` says each once. */
export const listChecks = (own: string[] | undefined, says: ListSays): string[] => says.known ? [...lessSaidByTheList(own ?? [], says.checks), ...says.checks] : [...(own ?? [])];

/**
 * Whether "without problems" holds of the step alone only: the list is not known, and steps before this one may leave the stock
 * otherwise than the file takes it to be. A plug has a board of its own, and nothing stands before a first step.
 */
export function aloneOnly(says: ListSays, project: Project, stepId: string, part: Part): boolean {
  if (says.known || part !== "pocket") return false;
  const at = project.steps.findIndex((s) => s.id === stepId);
  return project.steps.slice(0, Math.max(at, 0)).some((s) => !isSuppressed(s, project.steps));
}

/**
 * What a file's card says of its simulation: the list's alert, the checks of the file and of the list, and the line that it was
 * simulated without problems, null where the file's own simulation or the list found some.
 */
export function cardSays(asked: ListSays, own: { fromList?: boolean; problems: readonly SimProblem[]; checks?: string[]; built: { warnings: string[] } }, project: Project, stepId: string, part: Part) {
  const says = saysOfFile(asked, own);
  const found = listFindings(says, own.problems);
  const checks = listChecks(own.checks, says);
  const clean = own.problems.length > 0 || found ? null : cleanStatus(checkCount(fileChecks(own.built.warnings, checks)), aloneOnly(says, project, stepId, part));
  return { found, checks, clean };
}
