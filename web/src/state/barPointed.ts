// Which of a thread on the bar's places, a peg or a drawn thread, is pointed at: its row in a panel or the part in the 3D view, so
// that each lights the other. By the row's key (`pickRows`). Free of the window.

import { useSyncExternalStore } from "react";

export interface BarPointed {
  key: string;
  from: "row" | "view";
}

let pointed: BarPointed | null = null;
const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

export const barPointed = {
  get: (): BarPointed | null => pointed,
  set: (next: BarPointed | null) => {
    if (next?.key === pointed?.key && next?.from === pointed?.from) return;
    pointed = next;
    listeners.forEach((listener) => listener());
  },
  subscribe,
};

export const useBarPointed = (): BarPointed | null => useSyncExternalStore(subscribe, barPointed.get, () => null);
