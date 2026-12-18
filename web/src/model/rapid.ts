// What is said of the simulation's problem "a rapid move goes through material": which problems are one, and, for the one
// cause of the part's height this knows, how far the part's top lies below the stock's. Free of the window.

import type { Project } from "../core/types";
import { fmt } from "../state/model";
import { toThousandths } from "./depths";
import { partTop } from "./facingDepth";
import { isTied } from "./tie";

/** Whether the problems have a rapid move through material: told by the kind the simulation gives each. */
export function hasRapid(problems: readonly { kind: string }[]): boolean {
  return problems.some((p) => p.kind === "rapid");
}

/** The problems that are a rapid move through material, in the file's order. */
export const rapidOf = <P extends { kind: string }>(problems: readonly P[]): P[] => problems.filter((p) => p.kind === "rapid");

/** How a step's part stands below the stock: how far its top lies below the stock's top, and the thickness the stock could be where no part would then stand higher. */
export interface LowPart {
  /** mm, to a hundredth. */
  below: number;
  /** mm, to a hundredth; null where another part of the project stands higher than this one. */
  thin: number | null;
  /** The id of the model whose top this is: the lowest of the parts the step cuts. */
  model: number;
}

/**
 * Where a step has depths from a part whose top lies below the stock's top, and no facing comes before it in the list, the tool's
 * first move comes down at the stock's top and rapids into material that stands over the part: how far below, with the numbers.
 * Null otherwise.
 */
export function lowPart(project: Pick<Project, "steps" | "design" | "base">, stepId: string): LowPart | null {
  const index = project.steps.findIndex((s) => s.id === stepId);
  const step = project.steps[index];
  const design = project.design;
  if (!step || !design || !isTied(step)) return null;
  const thickness = project.base.thickness;
  // The tops of the parts whose shapes the step cuts: a part is as high as it stands and is lifted.
  const ids = new Set(step.regionIds.map((id) => design.regions.find((r) => r.id === id)?.feature?.model).filter((m): m is number => m !== undefined));
  const mine = (design.models ?? []).filter((m) => ids.has(m.id));
  if (mine.length === 0) return null;
  const lowest = mine.reduce((a, b) => (partTop(b) < partTop(a) ? b : a));
  const top = partTop(lowest);
  if (!(top < thickness - 1e-6)) return null;
  // A facing before it takes the material above the part off, where it goes down as far as the part's top, to the thousandth of a mm.
  const gap = thickness - top;
  const faced = project.steps.slice(0, index).some((s) => !s.suppressed && s.task.type === "facing" && typeof s.task.depth === "number" && toThousandths(s.task.depth) >= toThousandths(gap));
  if (faced) return null;
  // A thinner stock is advice only where no part of the project would then stand higher than it.
  const tallest = Math.max(...(design.models ?? []).map(partTop));
  return { below: Math.round(gap * 100) / 100, thin: tallest <= top + 1e-6 ? Math.round(top * 100) / 100 : null, model: lowest.id };
}

/** What to do about a part that stands lower than the stock: add a Facing before the step, or a thinner stock where that is open. */
export const lowPartAdvice = (low: LowPart): string => `Add a Facing before this operation${low.thin !== null ? `, or make the stock ${fmt(low.thin)} mm thick` : ""}.`;

/** The sentence of a part that stands lower than the stock: said as a fact, where the moves show that nothing cuts the material over it. */
export const lowPartSentence = (low: LowPart): string => `The part's top is ${fmt(low.below)} mm below the stock's top and nothing cuts that material first.`;
