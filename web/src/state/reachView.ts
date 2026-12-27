// Whether "Clearances" is on: the reach of the open step's bit as bands over the flat drawing of a bar, and the layer over the bar in
// the 3D views, one switch for all. A way of looking: kept in this browser, not in the project, and off until it is switched on.

import { useSyncExternalStore } from "react";

/** Where the browser keeps the choice. */
export const REACH_VIEW_KEY = "inlay.reachShown";

/** `storage` is asked for at each use, since a browser may refuse it. */
export function createReachView(storage: () => Pick<Storage, "getItem" | "setItem">) {
  let kept: boolean | null = null;
  const hearers = new Set<() => void>();
  const get = (): boolean => {
    if (kept === null) {
      try {
        kept = storage().getItem(REACH_VIEW_KEY) === "on";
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
        storage().setItem(REACH_VIEW_KEY, on ? "on" : "off");
      } catch {
        // Not kept: the bands are off next time.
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
export const reachView = createReachView(() => localStorage);

export const useReachSwitchedOn = (): boolean => useSyncExternalStore(reachView.hear, reachView.get, reachView.get);
