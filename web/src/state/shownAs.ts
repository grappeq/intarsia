// Whether the flat drawing of a side after a turn is shown as drawn or as the material lies. A way of looking: kept in this browser,
// not in the project.

import { useSyncExternalStore } from "react";

export type ShownAs = "drawn" | "lies";

/** Where the browser keeps the choice. */
export const SHOWN_AS_KEY = "inlay.shownAs";

/** `storage` is asked for at each use, since a browser may refuse it. */
export function createShownAs(storage: () => Pick<Storage, "getItem" | "setItem">) {
  let kept: ShownAs | null = null;
  const hearers = new Set<() => void>();
  const get = (): ShownAs => {
    if (kept === null) {
      try {
        kept = storage().getItem(SHOWN_AS_KEY) === "lies" ? "lies" : "drawn";
      } catch {
        kept = "drawn";
      }
    }
    return kept;
  };
  return {
    get,
    set(choice: ShownAs): void {
      if (choice === get()) return;
      kept = choice;
      try {
        storage().setItem(SHOWN_AS_KEY, choice);
      } catch {
        // Not kept: the drawing is shown as drawn next time.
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
export const shownAs = createShownAs(() => localStorage);

export const useShownAs = (): ShownAs => useSyncExternalStore(shownAs.hear, shownAs.get, shownAs.get);
