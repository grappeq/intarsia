// The task of a turn as an agent gives it, and what is written for it. A turn is given as one move (`about` and `angle`), as `moves` in
// order, or as the way the material is to lie (`up` and `front`, the faces as the material first lay). Whatever is given is written as the
// page writes it, its fewest moves (`turnFields`), so that an agent and the page's panel give the same file. Free of the window and of
// the core.

import type { Face, Step, TurnStep } from "../core/types";
import { changeOfTask, changeTo, ALL_LIES, FACES, frontOf, turnFields, upOf, type Move, type Rot } from "../model/lie";
import { coreAngle } from "../model/slant";
import { lieAtIndex } from "../state/turnPanel";

/** What an input is refused for, in words. */
export type Refusal = string | null;

/** The keys a turn's task has. */
export const TURN_TASK_KEYS = ["about", "angle", "moves", "up", "front", "to"] as const;

const AXES = ["x", "y", "z"];
const ANGLES = [90, 180, 270];
const FACE_LIST = FACES.join(", ");

const aboutRefused = (about: unknown) =>
  `A move of a turn is about "x", "y" or "z": ${JSON.stringify(about)} is none of them. "x" tips the material toward or away from you, "y" rolls it to the left or right, "z" spins it on the bed.`;
const angleRefused = (angle: unknown) => `A move of a turn is by 90, 180 or 270 degrees: ${JSON.stringify(angle)} is none of them.`;

/** Why a move is refused, or null. `where` says which one, for a list of moves. */
function moveRefused(move: unknown, where: string): Refusal {
  if (typeof move !== "object" || move === null || Array.isArray(move)) return `${where} must be an object: { about, angle }.`;
  const { about, angle, ...rest } = move as Record<string, unknown>;
  const other = Object.keys(rest)[0];
  if (other) return `${where}.${other} is not part of a move. A move has about and angle.`;
  if (!AXES.includes(about as string)) return aboutRefused(about);
  if (!ANGLES.includes(angle as number)) return angleRefused(angle);
  return null;
}

const isDirection = (v: unknown) => Array.isArray(v) && v.length === 3 && v.every((n) => typeof n === "number" && Number.isFinite(n)) && v.some((n) => n !== 0);

/** What in a turn's task is refused, in plain words: one form only, and each field one that makes a lie. Null for no task, or a good one. */
export function turnTaskRefused(task: Record<string, unknown> | undefined, axis = false): Refusal {
  if (task === undefined) return null;
  // face is of the 4th axis alone, and is listed there alone; on the bed it is refused by the command.
  const keys: readonly string[] = axis ? [...TURN_TASK_KEYS, "face"] : TURN_TASK_KEYS;
  for (const key of Object.keys(task)) {
    if (key !== "face" && !keys.includes(key)) return `task.${key} is not a setting of a turn. It has: ${keys.join(", ")}.`;
  }
  const one = task.about !== undefined || task.angle !== undefined;
  const faces = task.up !== undefined || task.front !== undefined;
  const forms = [one, task.moves !== undefined, faces, task.to !== undefined, task.face !== undefined].filter(Boolean).length;
  if (forms > 1) return "Give a turn one way only: about and angle (one move), moves (in order), or up and front (the way the material is to lie), or on the 4th axis to (an angle) or face (the face to bring up). Not two of them together.";
  if (task.to !== undefined && !(typeof task.to === "number" && Number.isFinite(task.to))) return `task.to is the angle the bar is turned to, in degrees: ${JSON.stringify(task.to)} is no number.`;
  if (task.face !== undefined && !isDirection(task.face)) return `task.face is the direction a face looks out to in the material as it first lay, three numbers [x, y, z]: ${JSON.stringify(task.face)} is none.`;
  if (task.about !== undefined && !AXES.includes(task.about as string)) return aboutRefused(task.about);
  if (task.angle !== undefined && !ANGLES.includes(task.angle as number)) return angleRefused(task.angle);
  if (task.moves !== undefined) {
    if (!Array.isArray(task.moves) || task.moves.length === 0) return "task.moves is a list of moves, one at least: [{ about, angle }, ...].";
    for (const [i, move] of task.moves.entries()) {
      const refused = moveRefused(move, `task.moves[${i}]`);
      if (refused) return refused;
    }
  }
  if (faces) {
    if (task.up === undefined || task.front === undefined) return "A turn given by the way the material is to lie needs both up and front: the face that is up and the face at the front.";
    for (const key of ["up", "front"] as const) {
      if (!(FACES as readonly unknown[]).includes(task[key])) return `task.${key} is a face of the material as it first lay: ${FACE_LIST}. ${JSON.stringify(task[key])} is none of them.`;
    }
    const lie = lieOfFaces(task.up as Face, task.front as Face);
    if (!lie) {
      return task.up === task.front
        ? `The face up and the face at the front cannot be the same face (${task.up}).`
        : `The face up and the face at the front must meet at an edge: ${task.up} and ${task.front} are opposite faces, and the material cannot lie so.`;
    }
  }
  return null;
}

/** The lie with `up` up and `front` at the front, as the faces of the material as it first lay; none where the two are the same face or opposite faces. */
export function lieOfFaces(up: Face, front: Face): Rot | null {
  return ALL_LIES.find((lie) => upOf(lie) === up && frontOf(lie) === front) ?? null;
}

/** How the material lies before the step at `index`: the turns above it that count (the panel's own working, `lieAtIndex`). */
export const lieBefore = (steps: readonly Step[], index: number): Rot => lieAtIndex(steps, index);

type Fields = Pick<TurnStep, "about" | "angle" | "moves" | "to">;

/**
 * The turn a task comes to, written as the page writes it: its fewest moves. `before` is how the material lies before the step. For a
 * task that gives `about` or `angle` alone, the missing one is about Y or by 180, as for a new turn: a task replaces the turn, none of the old one is kept.
 * The caller has run `turnTaskRefused`.
 */
export function turnFieldsOf(task: Record<string, any> | undefined, before: Rot): Fields {
  if (task?.to !== undefined) return { to: coreAngle(task.to) };
  if (task?.up !== undefined) return turnFields(changeTo(before, lieOfFaces(task.up, task.front)!));
  if (task?.moves !== undefined) return turnFields(changeOfTask({ moves: task.moves as Move[] }));
  const move: Move = { about: task?.about ?? "y", angle: task?.angle ?? 180 };
  return turnFields(changeOfTask(move));
}
