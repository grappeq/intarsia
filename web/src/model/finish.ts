// A step that finishes a part's slopes and curves with a ball end mill: the limits of its two numbers and the line under its
// picture. The sums are the core's (`stepoverForScallop`, `scallopHeight`); free of the window, so that it can be tested.

import { ballWidthForRidge } from "../components/ridge";
import type { Tool } from "../core/types";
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
