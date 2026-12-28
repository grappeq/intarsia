// "Pick faces of the part in 3D" of a lathe profile: whether the open step asks for the 3D view to pick them in. While it does, the
// view is the 3D one; a click on a face picks or takes it away there whether or not it asks. Free of the window.

import { useSyncExternalStore } from "react";

let asked: string | null = null;
const listeners = new Set<() => void>();
const set = (next: string | null) => {
  if (next === asked) return;
  asked = next;
  listeners.forEach((listener) => listener());
};

export const faceAsk = {
  ask: (stepId: string) => set(stepId),
  stop: () => set(null),
  stepId: (): string | null => asked,
  subscribe: (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
};

/** Whether the step `stepId` asks for the view. */
export function useFaceAsked(stepId: string | null): boolean {
  const waits = useSyncExternalStore(faceAsk.subscribe, faceAsk.stepId, () => null);
  return stepId !== null && waits === stepId;
}
