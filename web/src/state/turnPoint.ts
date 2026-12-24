// The point of a part that a turn keeps in place: the toolbar's reference point of its box, and the point of its height Z is of.
// Kept here, outside any one component, so that the toolbar and the Rotate mode's rings turn a part about the same point.

import { useSyncExternalStore } from "react";
import type { ZRef } from "./arrangeParts";

export interface TurnPoint {
  /** Which of the nine points of the box, as an index of the toolbar's grid read from the top left. */
  anchor: number;
  zRef: ZRef;
}

let point: TurnPoint = { anchor: 6, zRef: "top" };
const listeners = new Set<() => void>();

/** Changes the point, and tells whoever shows it. The same point is no change. */
export function setTurnPoint(change: Partial<TurnPoint>): void {
  const next = { ...point, ...change };
  if (next.anchor === point.anchor && next.zRef === point.zRef) return;
  point = next;
  listeners.forEach((listener) => listener());
}

/** The point as it is now, for a turn to read when it is made. */
export const turnPoint = (): TurnPoint => point;

/** The point, and the changes to it; the component is drawn again when it changes. */
export function useTurnPoint(): TurnPoint & { setAnchor: (anchor: number) => void; setZRef: (zRef: ZRef) => void } {
  const now = useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    () => point,
  );
  return { ...now, setAnchor: (anchor) => setTurnPoint({ anchor }), setZRef: (zRef) => setTurnPoint({ zRef }) };
}

const FIRST: TurnPoint = { anchor: 6, zRef: "top" };
let forProject: string | null = null;

/** Called with the open project's id: the point is put back to its first when another project is opened. The first call only notes the project. */
export function turnPointForProject(id: string): void {
  if (forProject !== null && forProject !== id) setTurnPoint(FIRST);
  forProject = id;
}
