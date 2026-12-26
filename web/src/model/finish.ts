// A step that finishes a part's slopes and curves with a ball end mill: the limits of its two numbers and the line under its
// picture. The sums are the core's (`stepoverForScallop`, `scallopHeight`); free of the window, so that it can be tested.

import { ballWidthForRidge } from "../components/ridge";
import type { FinishOp, Tool } from "../core/types";
import { fmt } from "../state/model";

/** The least ridge that can be typed, mm: the finest the field shows. */
export const RIDGE_LEAST = 0.001;

/** The tool where it is a ball end mill, which alone has a stepover to show. */
export const ballOf = (tool: Tool | undefined): Tool | undefined => (tool?.kind === "ball_end" && tool.diameter > 0 ? tool : undefined);

/** The highest ridge that can be typed for a ball, mm: its radius, where its passes are its whole width apart. */
export const ridgeMost = (ball: Tool): number => ball.diameter / 2;

/** The least stepover that can be typed for a ball, mm: the one that leaves the least ridge, up to the next thousandth. */
export function stepoverLeast(ball: Tool): number {
  return Math.ceil((ballWidthForRidge(ball.diameter, RIDGE_LEAST) ?? 0) * 1000) / 1000;
}

/** The ridge as the step keeps it, from the height the core works out for a typed stepover; null for none. */
export function ridgeKept(height: number | null | undefined): number | null {
  return typeof height === "number" && Number.isFinite(height) && height > 0 ? Number(height.toPrecision(12)) : null;
}

/** The line under the picture. `stepover` is missing while no ball end mill is chosen, or the core has not answered yet. */
export function ridgeLine(ridge: number, stepover: number | undefined, ball: boolean): string {
  if (!ball) return "Choose a ball end mill to see the stepover.";
  if (stepover === undefined) return "Drawn higher than they are.";
  return `Ridges ${fmt(ridge)} mm high between passes ${fmt(stepover)} mm apart. Drawn higher than they are.`;
}

/** What a typed stepover was asked about: the step's ball end mill and its ridge as they were then. */
export type RidgeAsked = Pick<FinishOp, "toolId" | "ridge">;

/**
 * A stepover typed on the page, made into the ridge by `height` a moment later. The answer is dropped where a later stepover
 * has been typed since, or the step's ball or ridge is no longer what was asked about: it would be another ball's ridge, or
 * would write over a newer one.
 */
export function stepoverTyping(height: (ball: Tool, stepover: number) => Promise<number | null>) {
  let latest = 0;
  return async (ball: Tool, asked: RidgeAsked, stepover: number, write: (change: (task: FinishOp) => FinishOp) => void): Promise<void> => {
    const mine = ++latest;
    const ridge = ridgeKept(await height(ball, stepover));
    if (ridge === null || mine !== latest) return;
    write((task) => (task.toolId === asked.toolId && task.ridge === asked.ridge ? { ...task, ridge } : task));
  };
}
