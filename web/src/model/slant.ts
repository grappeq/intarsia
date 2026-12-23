// A slant: a bar on the 4th axis at an angle that is none of 0, 90, 180 and 270, which are four of the 24 lies. The page's arithmetic of
// lies (`lie.ts`) has no slant in it, so whatever reads how the material lies asks here first. Free of the window and of the core.

import type { Project, Step, StepSide } from "../core/types";

/**
 * The angle as the core keeps it (`axis/angle.rs`): within one turn, to a thousandth of a degree. Every angle of a turn the page compares,
 * classes or shows goes through here.
 */
export const coreAngle = (degrees: number): number => (Math.round((((degrees % 360) + 360) % 360) * 1000) % 360000) / 1000;

/** True for an angle that is no quarter. */
export const isSlantAngle = (angle: number): boolean => coreAngle(angle) % 90 !== 0;

/** True for the core's rotation at a slant: rows of numbers that are not all whole. */
export const isSlantRotation = (rotation: readonly (readonly number[])[] | undefined | null): boolean =>
  !!rotation && rotation.length === 3 && rotation.some((row) => row.some((v) => !Number.isInteger(v)));

/** The rotation about X of a bar at `angle`, row by row, as the core has it (`turn/slant.rs`). */
export function slantRotation(angle: number): number[][] {
  const a = (coreAngle(angle) * Math.PI) / 180;
  const [s, c] = [Math.sin(a), Math.cos(a)];
  return [
    [1, 0, 0],
    [0, c, -s],
    [0, s, c],
  ];
}

/** True where a turn of the list, not suppressed, takes the bar to a slant. */
export const hasSlantTurn = (project: Pick<Project, "steps">): boolean =>
  project.steps.some((step: Step) => step.task?.type === "turn" && step.task.to !== undefined && !step.suppressed && isSlantAngle(step.task.to));

/** What names the page a place found at a slant is on, to go after the place: the angle the bar is at on that side, as the core says it. */
export const turnedWords = (angle: number | undefined): string => (angle === undefined ? "with the bar at a slant" : `with the bar turned to ${coreAngle(angle)}°`);

/** A size as the core says it, where all of it is there: width, depth and thickness, mm. */
export const sizeSaid = (size: readonly number[] | undefined): [number, number, number] | null =>
  size && size.length === 3 && size.every((v) => Number.isFinite(v) && v > 0) ? [size[0], size[1], size[2]] : null;

/**
 * The angle and the size of a step as the core says them (`stepSides`): `angle` null on the bed, `slant` where no face is up, and
 * `size` (width, depth, thickness) null where the core has not said all of it. At a slant there is no other source of the size.
 */
export function saidOfStep(side: Pick<StepSide, "face" | "angle" | "size"> | undefined | null): { angle: number | null; slant: boolean; size: [number, number, number] | null } {
  const angle = side?.angle === undefined ? null : coreAngle(side.angle);
  return { angle, slant: side?.face === null || (angle !== null && isSlantAngle(angle)), size: sizeSaid(side?.size) };
}
