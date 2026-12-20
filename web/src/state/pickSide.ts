// The side the switch above the 3D view is on while no step is open: shapes are picked for it, the view shows it, and a new step goes
// to it. Kept for the open project only, in the page's memory, not in the project: it is a way of looking, not part of the work.

import { useSyncExternalStore } from "react";

export function createPickSide() {
  let kept: { project: string; side: number } | null = null;
  const hearers = new Set<() => void>();
  return {
    /** The side chosen for the project, or null where none is, as when the project is another from the one it was chosen for. */
    get: (project: string): number | null => (kept && kept.project === project ? kept.side : null),
    set(project: string, side: number | null): void {
      const same = side === null ? kept === null || kept.project !== project : kept?.project === project && kept.side === side;
      if (same) return;
      kept = side === null ? null : { project, side };
      for (const hearer of [...hearers]) hearer();
    },
    hear(hearer: () => void): () => void {
      hearers.add(hearer);
      return () => hearers.delete(hearer);
    },
    /** What changes with every setting, for a hook to tell it from another. */
    looks: (): string => (kept ? `${kept.project}|${kept.side}` : ""),
  };
}

/** The one switch there is for the page. */
export const pickSide = createPickSide();

/** The side the switch is on for a project, null where none is chosen; the view is drawn again when it changes. */
export function usePickSide(project: string): number | null {
  useSyncExternalStore(pickSide.hear, pickSide.looks);
  return pickSide.get(project);
}
