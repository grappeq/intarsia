// How an agent is told of the simulation's problems: each with its kind and, for a rapid move through material, where it went, what it
// lies over (`over`, as the depth table names it) and, for the list as a whole, the cause where it is certain. The grouping is the
// page's own (`rapidMoves`), so that the agent and the alert say the same.

import { core } from "../core/client";
import type { Project, SimProblem, StepSide } from "../core/types";
import { hasRapid } from "../model/rapid";
import { rapidMoves, type RapidMoves } from "../model/rapidMoves";
import { isTied } from "../model/tie";
import { sidesKey } from "../state/turn";
import { sidesQuestion } from "../state/sidesAsked";

/** The most problems of a file told one by one. */
export const PROBLEMS_MOST = 20;

/**
 * The rapid moves of a step's problems, grouped as the page does: the core is asked for the step's cuts, which give the levels their
 * letters, where the step is tied to a part. Null where there is no rapid move through material.
 */
export async function rapidAbout(problems: readonly SimProblem[], project: Project, stepId: string): Promise<RapidMoves | null> {
  if (!hasRapid(problems)) return null;
  const step = project.steps.find((s) => s.id === stepId);
  let cuts = null;
  if (step && isTied(step)) {
    try {
      const said = await core.call("stepCuts", project, stepId);
      cuts = said && "cuts" in said ? said.cuts : null;
    } catch {
      cuts = null;
    }
  }
  let sides: StepSide[] = [];
  if (sidesKey(project.steps) !== "") {
    try {
      sides = await core.call("stepSides", sidesQuestion(project));
    } catch {
      sides = [];
    }
  }
  return rapidMoves(problems, project, stepId, cuts, sides);
}

/** `rapidAbout` of each step of a list that has a rapid move through material, by step id. */
export async function rapidAboutSteps(steps: readonly { stepId: string; problems: readonly SimProblem[] }[], project: Project): Promise<Map<string, RapidMoves>> {
  const out = new Map<string, RapidMoves>();
  for (const step of steps) {
    const moves = await rapidAbout(step.problems, project, step.stepId);
    if (moves) out.set(step.stepId, moves);
  }
  return out;
}

/** The cause as one sentence: what is certain and what to do. */
export const causeSaid = (moves: RapidMoves | null | undefined): string | undefined => (moves?.cause ? `${moves.cause.text}${moves.cause.advice ? ` ${moves.cause.advice}` : ""}` : undefined);

/**
 * What an agent is told of a file's problems: how many, the first of them each with its kind (and `at` for a rapid move through
 * material, which the core gives), and where `moves` are given, for a rapid move what it lies over, and the cause where it is certain.
 */
export function problemsSaid(problems: readonly SimProblem[], moves?: RapidMoves | null) {
  const over = new Map<SimProblem, string>();
  for (const group of moves?.groups ?? []) if (group.name) for (const move of group.moves) over.set(move.problem, group.name);
  const cause = causeSaid(moves);
  return {
    problemCount: problems.length,
    ...(problems.length > 0
      ? { problems: problems.slice(0, PROBLEMS_MOST).map((p) => (over.has(p) ? { ...p, over: over.get(p) } : p)) }
      : {}),
    ...(cause ? { cause } : {}),
  };
}
