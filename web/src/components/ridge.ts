// A ball end mill's stepover and the ridge it leaves, kept free of the window so that they can be tested.
import type { Tool } from "../core/types";

/** The ridge a ball's stepover is suggested for, mm: as the core suggests it. */
export const RIDGE_DEFAULT = 0.01;

/** Whether a cutting row of this tool has a Ridge beside its stepover: a ball end mill's does. */
export const hasRidge = (tool: Pick<Tool, "kind">): boolean => tool.kind === "ball_end";

/** A ridge height as the cell shows it: three figures, so that what was typed comes back as typed. */
export function ridgeShown(height: number | null | undefined): number | undefined {
  return typeof height === "number" && Number.isFinite(height) && height >= 0 ? Number(height.toPrecision(3)) : undefined;
}

/**
 * The stepover for a ridge the core worked out the width for: to four decimals of a mm, rounded down so that the
 * ridge it leaves is not above the one asked for, and no wider than the tool. Nothing for a ridge that gives
 * no stepover (0, or not worked out).
 */
export function stepoverOfRidge(width: number | null | undefined, diameter: number): number | undefined {
  if (typeof width !== "number" || !Number.isFinite(width)) return undefined;
  const stepover = Math.floor(Math.min(width, diameter) * 10000 + 1e-6) / 10000;
  return stepover > 0 ? stepover : undefined;
}

/**
 * The width a ball of this diameter cuts when its passes leave ridges `height` mm high: `2 sqrt(h (2R - h))`, the whole
 * diameter from a height of R up. As `Tool::stepover_for_scallop` in the core; a test holds the two to the same numbers.
 */
export function ballWidthForRidge(diameter: number, height: number): number | undefined {
  if (!(diameter > 0) || !Number.isFinite(height) || height < 0) return undefined;
  const radius = diameter / 2;
  return height >= radius ? diameter : Math.min(2 * Math.sqrt(height * (2 * radius - height)), diameter);
}

/** The stepover of a ball for a ridge, as a row keeps it (`stepoverOfRidge` of the width it cuts); nothing for a ridge that gives none. */
export function ballStepoverForRidge(diameter: number, height: number): number | undefined {
  return stepoverOfRidge(ballWidthForRidge(diameter, height), diameter);
}

/** What the Ridge cell says under a ridge too high for the tool: the passes then do not meet. */
export const RIDGE_HINT = "Type it: the stepover follows";

/** A new row's stepover, mm: the one the model suggests for a ball (from its ridge of `RIDGE_DEFAULT`), else a share of the diameter. */
export function newRowStepover(kind: Tool["kind"], diameter: number): number {
  if (kind === "v_bit") return 0.2;
  if (kind === "corner_round") return 0.5;
  if (kind === "ball_end") {
    const fromRidge = ballStepoverForRidge(diameter, RIDGE_DEFAULT);
    if (fromRidge !== undefined) return fromRidge;
  }
  return Math.round(diameter * 400) / 1000;
}
