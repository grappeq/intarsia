// The grid and the thickness a snapshot of the stock's timeline is on. After a quarter spin on the bed, or with an edge up, each snapshot has
// its own (`gridSize(at)`, `thicknessAsItLies(at)`); the timeline's own `nx`, `ny` and `thickness` are the first lie's. A core that does
// not say them has every snapshot on the timeline's. Free of the window and of the core, so that it can be tested.

import type { StockTimeline } from "../core/types";

/** What a snapshot lies on: the cells along X and Y of its heights, how thick the material is as it lies there, and where the grid begins. */
export interface SnapshotGrid {
  nx: number;
  ny: number;
  thickness: number;
  /** Where the first cell begins, [x, y] mm; [0, 0] where the core does not say. */
  start: [number, number];
}

/** The first lie's grid: the timeline's own. */
export const firstGrid = (result: Pick<StockTimeline, "nx" | "ny" | "thickness">): SnapshotGrid => ({ nx: result.nx, ny: result.ny, thickness: result.thickness, start: [0, 0] });

/** The grid of the snapshot at point `at` of the list (0 the fresh stock, n after step n): its own, else the timeline's. */
export function snapshotGrid(result: Pick<StockTimeline, "nx" | "ny" | "thickness" | "snapshots">, at: number): SnapshotGrid {
  const shot = result.snapshots[at];
  return {
    nx: shot?.nx ?? result.nx,
    ny: shot?.ny ?? result.ny,
    thickness: shot?.thickness ?? result.thickness,
    start: shot?.start ?? [0, 0],
  };
}

/** Whether the snapshot at `at` is on another grid or thickness than the first lie's: after a quarter spin or with an edge up. */
export function isOtherGrid(result: Pick<StockTimeline, "nx" | "ny" | "thickness" | "snapshots">, at: number): boolean {
  const own = snapshotGrid(result, at);
  return own.nx !== result.nx || own.ny !== result.ny || own.thickness !== result.thickness;
}
