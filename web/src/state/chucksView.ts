// Whether "Show chucks" is on: what holds a bar on the 4th axis (the chucks, their jaws, the tailstock) and its names, drawn in the
// 3D views, one switch for all. A way of looking: kept in this browser, not in the project, and off until it is switched on.

import { useSyncExternalStore } from "react";

/** Where the browser keeps the choice. */
export const CHUCKS_VIEW_KEY = "inlay.chucksShown";

/** `storage` is asked for at each use, since a browser may refuse it. */
export function createChucksView(storage: () => Pick<Storage, "getItem" | "setItem">) {
  let kept: boolean | null = null;
  const hearers = new Set<() => void>();
  const get = (): boolean => {
    if (kept === null) {
      try {
        kept = storage().getItem(CHUCKS_VIEW_KEY) === "on";
      } catch {
        kept = false;
      }
    }
    return kept;
  };
  return {
    get,
    set(on: boolean): void {
      if (on === get()) return;
      kept = on;
      try {
        storage().setItem(CHUCKS_VIEW_KEY, on ? "on" : "off");
      } catch {
        // Not kept: the chucks are hidden next time.
      }
      for (const hearer of [...hearers]) hearer();
    },
    hear(hearer: () => void): () => void {
      hearers.add(hearer);
      return () => hearers.delete(hearer);
    },
  };
}

/** The one choice there is for the page. */
export const chucksView = createChucksView(() => localStorage);

export const useChucksShown = (): boolean => useSyncExternalStore(chucksView.hear, chucksView.get, chucksView.get);
