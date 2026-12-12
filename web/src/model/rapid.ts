// What is said above the simulation's problem "a rapid move goes through the stock": that the file is not to be run, and, for the one
// cause this knows, what to do. Free of the window.

import type { Project } from "../core/types";
import { fmt } from "../state/model";
import { toThousandths } from "./depths";
import { partTop } from "./facingDepth";
import { isTied } from "./tie";

/** The problem the simulation says of a rapid move through material. */
export const RAPID_PROBLEM = /a rapid move goes through the stock/;

/** The first line of the box where the problem is there. */
export const RAPID_FIRST = "Do not run this file: the tool moves fast through material.";

/** Whether the problems have a rapid move through the stock. */
export function hasRapid(problems: readonly { message: string }[]): boolean {
  return problems.some((p) => RAPID_PROBLEM.test(p.message));
}

/**
 * Where a step has depths from a part whose top lies below the stock's top, and no facing comes before it in the list, the tool's
 * first move comes down at the stock's top and rapids into material that stands over the part: said with the numbers. Null otherwise.
 */
export function lowPartHint(project: Pick<Project, "steps" | "design" | "base">, stepId: string): string | null {
  const index = project.steps.findIndex((s) => s.id === stepId);
  const step = project.steps[index];
  const design = project.design;
  if (!step || !design || !isTied(step)) return null;
  const thickness = project.base.thickness;
  // The tops of the parts whose shapes the step cuts: a part is as high as it stands and is lifted.
  const ids = new Set(step.regionIds.map((id) => design.regions.find((r) => r.id === id)?.feature?.model).filter((m): m is number => m !== undefined));
  const tops = (design.models ?? []).filter((m) => ids.has(m.id)).map(partTop);
  if (tops.length === 0) return null;
  const top = Math.min(...tops);
  if (!(top < thickness - 1e-6)) return null;
  // A facing before it takes the material above the part off, where it goes down as far as the part's top, to the thousandth of a mm.
  const gap = thickness - top;
  const faced = project.steps.slice(0, index).some((s) => !s.suppressed && s.task.type === "facing" && typeof s.task.depth === "number" && toThousandths(s.task.depth) >= toThousandths(gap));
  if (faced) return null;
  const below = Math.round(gap * 100) / 100;
  // A thinner stock is advice only where no part of the project would then stand higher than it.
  const tallest = Math.max(...(design.models ?? []).map(partTop));
  const thin = tallest <= top + 1e-6 ? `, or make the stock ${fmt(Math.round(top * 100) / 100)} mm thick` : "";
  // A likely cause, not a certain one: what the simulation found is the file's moves.
  return `The part's top is ${fmt(below)} mm below the stock's top: if nothing cuts that material first, add a Facing before this operation${thin}.`;
}

/** The lines to put at the head of a step's box of problems: none where the simulation found no rapid move through material. */
export function rapidLines(problems: readonly { message: string }[], project: Pick<Project, "steps" | "design" | "base">, stepId: string): string[] {
  if (!hasRapid(problems)) return [];
  const hint = lowPartHint(project, stepId);
  return hint ? [RAPID_FIRST, hint] : [RAPID_FIRST];
}
