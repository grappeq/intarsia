// "Bring a face up" on the 4th axis: the open turn's panel asks for a face, the 3D view gives the direction the clicked face looks to
// in the material as it first lay, and the core says the angle that brings it up, or why none does. Nothing here knows of the window.

import { useSyncExternalStore } from "react";
import type { BroughtUp, Step } from "../core/types";
import { barAngle } from "./axisTurn";

export type Vec3 = [number, number, number];

let asked: { stepId: string; take: (direction: Vec3) => void } | null = null;
const listeners = new Set<() => void>();
const set = (next: typeof asked) => {
  asked = next;
  listeners.forEach((listener) => listener());
};

/** The one face asked for: by which turn step, and what takes it. */
export const bringAsk = {
  ask: (stepId: string, take: (direction: Vec3) => void) => set({ stepId, take }),
  stop: () => {
    if (asked) set(null);
  },
  /** The turn that waits for a face, or null. */
  stepId: (): string | null => asked?.stepId ?? null,
  /** Hands the face to the turn that asked, once. Nothing where none did. */
  take: (direction: Vec3) => {
    const from = asked;
    if (!from) return;
    set(null);
    from.take(direction);
  },
  subscribe: (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
};

/** Whether the step `stepId` waits for a face. */
export function useBringAsked(stepId: string | null): boolean {
  const waits = useSyncExternalStore(bringAsk.subscribe, bringAsk.stepId, () => null);
  return stepId !== null && waits === stepId;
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
