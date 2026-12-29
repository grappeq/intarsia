// Whether the open step asks for the 3D view to pick in, faces of a lathe profile or grooves: from when its panel opens. While it does, the
// view is the 3D one; a click there picks or takes away whether or not it asks. Free of the window.

import { useSyncExternalStore } from "react";

let asked: string | null = null;
const listeners = new Set<() => void>();
const set = (next: string | null) => {
  if (next === asked) return;
  asked = next;
  listeners.forEach((listener) => listener());
};

export const pickAsk = {
  ask: (stepId: string) => set(stepId),
  stop: () => set(null),
  stepId: (): string | null => asked,
  subscribe: (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
};

/** Whether the step `stepId` asks for the view. */
export function usePickAsked(stepId: string | null): boolean {
  const waits = useSyncExternalStore(pickAsk.subscribe, pickAsk.stepId, () => null);
  return stepId !== null && waits === stepId;
}
