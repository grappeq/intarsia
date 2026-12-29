// "Bring a face up" on the 4th axis: while a turn is open its panel asks for faces, the 3D view gives the direction a clicked face
// looks to in the material as it first lay, and the core says the angle that brings it up, or why none does. Nothing here knows of the
// window.

import type { BroughtUp, Step } from "../core/types";
import { barAngle } from "./axisTurn";

export type Vec3 = [number, number, number];

let asked: { stepId: string; take: (direction: Vec3) => void } | null = null;

/** The faces asked for: by which turn step, and what takes them. It stays asked until it is stopped. */
export const bringAsk = {
  ask: (stepId: string, take: (direction: Vec3) => void) => {
    asked = { stepId, take };
  },
  stop: () => {
    asked = null;
  },
  /** The turn that asks for faces, or null. */
  stepId: (): string | null => asked?.stepId ?? null,
  /** Hands a face to the turn that asks. Nothing where none does. */
  take: (direction: Vec3) => asked?.take(direction),
};

/**
 * What takes the faces clicked while the turn `stepId` is open. The core answers in its own time: of two quick clicks the last one
 * counts, whichever is answered first, and `drop` (the panel left, an angle typed or chosen) does away with all still unanswered.
 * `steps` is read as a face is clicked.
 */
export function faceClicks(stepId: string, steps: () => readonly Step[], call: (angle: number, direction: Vec3) => Promise<BroughtUp>, done: (answer: { angle: number } | { warn: string }) => void) {
  let last = 0;
  return {
    take: async (direction: Vec3) => {
      const mine = ++last;
      const answer = await bringToAngle(steps(), stepId, direction, call);
      if (mine === last) done(answer);
    },
    drop: () => {
      last++;
    },
  };
}

/**
 * The angle the turn `stepId` takes to bring a face up that looks to `direction` in the material as it first lay, the core asked with
 * the angle the bar is at before the turn (`angleBringingUp`); or the line to say, the core's own, where it cannot: the face leans
 * along the bar, and the turn is left as it is.
 */
export async function bringToAngle(steps: readonly Step[], stepId: string, direction: Vec3, call: (angle: number, direction: Vec3) => Promise<BroughtUp>): Promise<{ angle: number } | { warn: string }> {
  const at = steps.findIndex((step) => step.id === stepId);
  try {
    const answer = await call(barAngle(steps, at < 0 ? steps.length : at), direction);
    return "refused" in answer ? { warn: answer.refused } : { angle: answer.angle };
  } catch (e) {
    return { warn: e instanceof Error ? e.message : String(e) };
  }
}
