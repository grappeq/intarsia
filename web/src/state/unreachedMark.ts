// The face, or the place, of a part that no side reaches, which a row of the part's table asked to have shown in 3D. Kept in the page's
// memory like the switch of the side (`pickSide`): a way of looking, not part of the project. A second click on the same row clears it.

import { useSyncExternalStore } from "react";
import type { UnreachedFace } from "../core/types";

/** What is marked: the part, and the entry of its table. The face's index is the core's (`UnreachedFace.face`), missing for a patch of triangles. */
export interface Marked {
  project: string;
  model: number;
  row: number;
  face?: number;
  at: [number, number];
  /** Where its middle lies above the bottom as the material first lay, mm. */
  height: number;
}

/** What a row of the table marks: the same for the same row of the same part. */
export const markOf = (project: string, model: number, row: number, one: Pick<UnreachedFace, "face" | "at" | "low" | "high">): Marked => ({
  project,
  model,
  row,
  ...(one.face !== undefined ? { face: one.face } : {}),
  at: one.at,
  height: (one.low + one.high) / 2,
});

export function createUnreachedMark() {
  let kept: Marked | null = null;
  let looks = 0;
  const hearers = new Set<() => void>();
  const tell = () => {
    looks++;
    for (const hearer of [...hearers]) hearer();
  };
  return {
    /** The mark of the project, null where there is none or it is of another project. */
    get: (project: string): Marked | null => (kept && kept.project === project ? kept : null),
    /** Marks the row, or clears the mark where it is the one marked. Returns whether it is marked now. */
    toggle(next: Marked): boolean {
      const same = kept !== null && kept.project === next.project && kept.model === next.model && kept.row === next.row;
      kept = same ? null : next;
      tell();
      return !same;
    },
    clear(): void {
      if (kept === null) return;
      kept = null;
      tell();
    },
    hear(hearer: () => void): () => void {
      hearers.add(hearer);
      return () => hearers.delete(hearer);
    },
    looks: (): number => looks,
  };
}

/** The one mark there is for the page. */
export const unreachedMark = createUnreachedMark();

/** The mark of a project, drawn again when it changes. */
export function useUnreachedMark(project: string): Marked | null {
  useSyncExternalStore(unreachedMark.hear, unreachedMark.looks);
  return unreachedMark.get(project);
}
