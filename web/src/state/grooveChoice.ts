// What the page holds of grooves beside the project: those picked in 3D with no step open, and whether the panel's row or a picked
// groove in the view is pointed at, so that each lights the other. Free of the window.

import { useSyncExternalStore } from "react";
import type { GrooveChoice } from "../model/grooves";

export type GroovePointed = "row" | "groove" | null;

let choice: GrooveChoice | null = null;
let pointed: GroovePointed = null;
const listeners = new Set<() => void>();
const told = () => listeners.forEach((listener) => listener());
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

export const grooveChoice = {
  get: (): GrooveChoice | null => choice,
  set: (next: GrooveChoice | null) => {
    choice = next;
    told();
  },
  clear: () => grooveChoice.set(null),
  pointed: (): GroovePointed => pointed,
  point: (next: GroovePointed) => {
    if (next === pointed) return;
    pointed = next;
    told();
  },
  subscribe,
};

export const useGrooveChoice = (): GrooveChoice | null => useSyncExternalStore(subscribe, grooveChoice.get, () => null);
export const useGroovePointed = (): GroovePointed => useSyncExternalStore(subscribe, grooveChoice.pointed, () => null);
