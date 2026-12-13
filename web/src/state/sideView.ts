// What the side view under the drawing and the pocket's table say to each other: the rows, the wood, the line the view cuts along
// and the bit, published by the table while it is shown, and read by the view and by the drawing, which marks where it cuts. And
// whether the view is open, as this browser keeps it. Kept apart from the app's state: it is of no use to a project, an undo or an
// agent, and goes with the table.

import { useSyncExternalStore } from "react";
import type { StepWood } from "../core/types";
import type { Group } from "../model/groups";
import type { Line, Strip } from "../model/sideView";

/** Where the browser keeps whether the side view is open. */
export const SIDE_VIEW_KEY = "inlay.sideView";

/** Whether the side view is open, by what is kept: shut only where it was shut; open for any other, or none. */
export const sideViewOpen = (kept: string | null): boolean => kept !== "closed";

/** What is kept of the choice to open or close the side view. */
export const keptSideView = (open: boolean): string => (open ? "open" : "closed");

/** The first bit of the step, as the side view draws it: its widths and how long its cutting edges are, mm; the edge null where the tool does not say. */
export interface SideBit {
  diameter: number;
  shank: number;
  edge: number | null;
  /** A ball end mill: its end is drawn round. */
  ball?: boolean;
}

/** What the table of the open step knows, for the side view and the drawing. */
export interface SideSource {
  stepId: string;
  groups: Group[];
  wood: StepWood | null;
  line: Line | null;
  /** Whether the core is still working out where the wood stands: until then the picture is of the whole stock, and says so. */
  waiting: boolean;
  bit: SideBit | null;
  /** Of a contour, the strip its tool cuts along the outlines; null for a step that clears its shapes. */
  strip?: Strip | null;
  thickness: number;
  /** The rows are of the step as it stands: what the part has in them is to be trusted for dropping a number typed as the part's own. */
  fresh: boolean;
}

let source: SideSource | null = null;
let open: boolean | null = null;
const listeners = new Set<() => void>();
const tell = () => listeners.forEach((l) => l());
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

/** The table's answer, or null when it is gone. */
export function publishSide(next: SideSource | null): void {
  if (next === source) return;
  source = next;
  tell();
}

/** What the table of the open step has published. */
export const useSideSource = (): SideSource | null => useSyncExternalStore(subscribe, () => source, () => null);

function readOpen(): boolean {
  if (open === null) {
    try {
      open = sideViewOpen(localStorage.getItem(SIDE_VIEW_KEY));
    } catch {
      open = true;
    }
  }
  return open;
}

/** Whether the side view is open. */
export const useSideOpen = (): boolean => useSyncExternalStore(subscribe, readOpen, () => true);

/** Opens or shuts the side view, and keeps it so in this browser. */
export function setSideOpen(on: boolean): void {
  open = on;
  try {
    localStorage.setItem(SIDE_VIEW_KEY, keptSideView(on));
  } catch {
    // Not kept: it is open next time.
  }
  tell();
}
