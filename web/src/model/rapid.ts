// What is said of the simulation's problem "a rapid move goes through material": which problems are one, and, for the one
// cause of the part's height this knows, how far the part's top lies below the stock's. Free of the window.

import type { PlacedModel, Project, StepSide } from "../core/types";
import { modelBox } from "../state/arrange";
import { fmt } from "../state/model";
import { toThousandths } from "./depths";
import { partTop } from "./facingDepth";
import { pointLying, sizeLying, upOf, type Rot } from "./lie";
import { sizeOfStock } from "./lyingAt";
import { isFirstLie, lieOf } from "./lying";
import { isTied } from "./tie";
import { isSlantRotation } from "./slant";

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

/** How high a part's top stands above the bottom the material lies on, as it lies in `lie`: its eight corners, taken as the material is turned. */
function topLying(model: PlacedModel, lie: Rot, size: readonly [number, number, number]): number {
  const [x0, y0, x1, y1] = modelBox(model);
  const lift = model.lift ?? 0;
  const corners = [x0, x1].flatMap((x) => [y0, y1].flatMap((y) => [lift, lift + model.size[2]].map((z) => pointLying(lie, size, [x, y, z])[2])));
  return Math.max(...corners);
}

/**
 * Where a step has depths from a part whose top lies below the stock's top, and no facing comes before it on its side, the tool's
 * first move comes down at the stock's top and rapids into material that stands over the part: how far below, with the numbers.
 * Both are of the material as it lies where the step is cut: `sides` (the core's, of the list) say how, and with none the material
 * lies as it first did. Null otherwise.
 */
export function lowPart(project: Pick<Project, "steps" | "design" | "base">, stepId: string, sides: readonly StepSide[] = []): LowPart | null {
  const index = project.steps.findIndex((s) => s.id === stepId);
  const step = project.steps[index];
  const design = project.design;
  if (!step || !design || !isTied(step)) return null;
  const side = sides.find((one) => one.stepId === stepId);
  // At a slant the part's tops as they stand are not known here: none is said, rather than the tops and thickness as first laid.
  if (isSlantRotation(side?.rotation)) return null;
  const lie = lieOf(side?.rotation);
  // The first lie, or one with the first face still up (a spin on the bed): the stock's thickness and the parts' tops are what they first were.
  const first = !lie || isFirstLie(lie);
  const stock = sizeOfStock(design, project.base.thickness);
  const thickness = lie ? sizeLying(lie, stock)[2] : project.base.thickness;
  const topOf = (model: PlacedModel): number => (first || !lie ? partTop(model) : topLying(model, lie, stock));
  // The tops of the parts whose shapes the step cuts: a part is as high as it stands and is lifted.
  const ids = new Set(step.regionIds.map((id) => design.regions.find((r) => r.id === id)?.feature?.model).filter((m): m is number => m !== undefined));
  const mine = (design.models ?? []).filter((m) => ids.has(m.id));
  if (mine.length === 0) return null;
  const lowest = mine.reduce((a, b) => (topOf(b) < topOf(a) ? b : a));
  const top = topOf(lowest);
  if (!(top < thickness - 1e-6)) return null;
  // A facing before it, on the same side, takes the material above the part off, where it goes down as far as the part's top, to the thousandth of a mm.
  const gap = thickness - top;
  const sameSide = (id: string) => !side || sides.find((one) => one.stepId === id)?.side === side.side;
  const faced = project.steps.slice(0, index).some((s) => !s.suppressed && s.task.type === "facing" && sameSide(s.id) && typeof s.task.depth === "number" && toThousandths(s.task.depth) >= toThousandths(gap));
  if (faced) return null;
  // A thinner stock is advice only where it means the same: the face first up is up, and no part of the project would then stand higher than it.
  const tallest = Math.max(...(design.models ?? []).map(topOf));
  // A round bar has no thickness to set: its diameter is the bar that is bought.
  const thinner = (!lie || upOf(lie) === "top") && !(project.base.held === "axis" && project.base.bar === "round");
  return { below: Math.round(gap * 100) / 100, thin: thinner && tallest <= top + 1e-6 ? Math.round(top * 100) / 100 : null, model: lowest.id };
}

/** What to do about a part that stands lower than the stock: add a Facing before the step, or a thinner stock where that is open. */
export const lowPartAdvice = (low: LowPart): string => `Add a Facing before this operation${low.thin !== null ? `, or make the stock ${fmt(low.thin)} mm thick` : ""}.`;

/** The sentence of a part that stands lower than the stock: said as a fact, where the moves show that nothing cuts the material over it. */
export const lowPartSentence = (low: LowPart): string => `The part's top is ${fmt(low.below)} mm below the stock's top and nothing cuts that material first.`;
