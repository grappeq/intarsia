// "Bring this face up": a face of a part in the 3D view, and the turn that lays the material with that face up. What it works out, free of
// the window: where a face looks out in the material as it first lay, which turn step it goes to, the step it makes, and the words of
// the refusal for a face that is at a slope. Which face is nearest, and the turn that brings it up, are the core's (`nearestFace`).

import type { Face, Nearest, Step, StepSide, Project } from "../core/types";
import { faceShort, FIRST_LIE, moved, turnFields, type Move, type Rot } from "../model/lie";
import { insertionIndex } from "../model/pickingFace";
import { sidesNow } from "../model/sidesNow";
import { isClick } from "../model/turnRings";
import { fmt } from "./model";
import { isTurn } from "./turn";
import { asItLayFields, lieAtIndex, lieBefore, newTurn, withFields } from "./turnPanel";

export type Vec3 = [number, number, number];

/** How far a face may be off a face of the material and still be taken as square to it, degrees: what the mesh's own rounding comes to. */
export const SQUARE_WITHIN = 0.05;

/**
 * Where a face looks out in the material as it first lay, from where it looks out in the view (`normal`), which shows the material as
 * it lies as `lie` (null for the first lie). A lie is a rotation, so its transpose undoes it.
 */
export function firstDirection(lie: Rot | null, normal: Vec3): Vec3 {
  const m = lie ?? FIRST_LIE;
  return [0, 1, 2].map((j) => m[0][j] * normal[0] + m[1][j] * normal[1] + m[2][j] * normal[2]) as Vec3;
}

/**
 * The face, as the run of triangles it is (`first`, `count`), that the triangle `triangle` of a part's mesh belongs to; null where the
 * faces say none. What is lit under the pointer while a face to bring up is asked for.
 */
export function faceRunAt<F extends { first: number; count: number }>(faces: readonly F[] | undefined, triangle: number): F | null {
  return faces?.find((face) => triangle >= face.first && triangle < face.first + face.count) ?? null;
}

/**
 * Where a flat face looks out, from all its triangles (`triangles`, the part's as it first lay), each counted by its area: a sliver
 * beside a hole gives its own direction only roughly, and a turn would be a thousandth of a degree off. `near` is where the triangle
 * clicked looks, which says which side is out, the winding not being trusted.
 */
export function flatDirection(triangles: Float32Array, face: { first: number; count: number }, near: Vec3): Vec3 {
  const sum: Vec3 = [0, 0, 0];
  for (let i = face.first; i < face.first + face.count; i++) {
    const [ax, ay, az, bx, by, bz, cx, cy, cz] = triangles.subarray(i * 9, i * 9 + 9);
    const [ux, uy, uz, vx, vy, vz] = [bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az];
    const n: Vec3 = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    const way = n[0] * near[0] + n[1] * near[1] + n[2] * near[2] < 0 ? -1 : 1;
    for (let k = 0; k < 3; k++) sum[k] += way * n[k];
  }
  const long = Math.hypot(...sum);
  return long > 0 ? (sum.map((v) => v / long) as Vec3) : near;
}

/** A press on a face while a turn asks for one: which pointer, where it went down, and where that face looks. */
export interface FacePress {
  id: number;
  x: number;
  y: number;
  direction: Vec3;
}

/**
 * The direction a release takes: that of the face that was under the pointer as it was pressed. The press may itself turn the bar, by
 * leaving a field with an angle typed in it, and the view is then made anew before the release. Null for a drag, another pointer, or a
 * press on no face.
 */
export const pressedFace = (press: FacePress | null, id: number, x: number, y: number): Vec3 | null =>
  press && press.id === id && isClick(press, { x, y }) ? press.direction : null;

/** A face of the material said as it comes up: "the front edge up", "the face first underneath up", "the face first up". */
export function comesUp(face: Face): string {
  return face === "top" ? "the face first up" : `${faceWords(face)} up`;
}

const faceWords = (face: Face): string => `the ${faceShort(face)}`;

/** Whether the face is square to the material, so that a quarter turn brings it up. */
export const isSquare = (nearest: Pick<Nearest, "degreesOff">): boolean => nearest.degreesOff <= SQUARE_WITHIN;

/**
 * The line a sloped face is refused with, where the menu was: how far it is from a face of the material and which is nearest.
 * Null for a face that is square.
 */
export function refusalWords(nearest: Pick<Nearest, "face" | "degreesOff">): string | null {
  if (isSquare(nearest)) return null;
  const off = fmt(nearest.degreesOff);
  return `This face is at ${off}° to the material: no quarter turn brings it up. Nearest: ${comesUp(nearest.face)}, ${off}° off.`;
}

/** Said where a face is up already, so that no turn is made. */
export const UP_ALREADY = "This face is up already.";

/** Whether "Bring this face up" is offered: not on the 4th axis, where a turn goes to an angle and none is made of a face. */
export const bringsUp = (project: Pick<Project, "base">): boolean => project.base.held !== "axis";

/** Where the turn goes: the open turn, or a new one in the list; and how the material lies there, before the turn. */
export type Place = { kind: "edit"; stepId: string; before: Rot } | { kind: "new"; index: number; before: Rot };

/**
 * Where "Bring this face up" puts its turn: into the turn that is open, or else a new turn at the end of the side the view shows (the
 * end of the list for the last side), as a new step of that side goes.
 */
export function placeFor(steps: readonly Step[], sides: readonly StepSide[], openId: string | null, side: number): Place {
  const open = steps.find((step) => step.id === openId);
  if (open && isTurn(open.task)) return { kind: "edit", stepId: open.id, before: lieBefore(steps, open.id) };
  const index = insertionIndex(steps, sidesNow(sides, steps), side);
  return { kind: "new", index, before: lieAtIndex(steps, index) };
}

/** The list after the face is brought up, and the step to open; null where nothing is made, with the reason to say. */
export function bringUp(steps: readonly Step[], place: Place, nearest: Nearest, material: Step["material"]): { steps: Step[]; open: string } | { said: string } {
  const refused = refusalWords(nearest);
  if (refused) return { said: refused };
  const moves = nearest.turn?.moves ?? [];
  const change = moves.reduce((lie, move) => moved(lie, { about: move.about, angle: move.angle } as Move), FIRST_LIE);
  if (place.kind === "edit") {
    const fields = moves.length > 0 ? turnFields(change) : asItLayFields();
    return { steps: steps.map((step) => (step.id === place.stepId ? withFields(step, fields) : step)), open: place.stepId };
  }
  if (moves.length === 0) return { said: UP_ALREADY };
  const made: Step = { ...newTurn(steps, material), task: { type: "turn", ...turnFields(change) } };
  return { steps: [...steps.slice(0, place.index), made, ...steps.slice(place.index)], open: made.id };
}
