import { describe, expect, it } from "vitest";
import { firstGrid, isOtherGrid, snapshotGrid } from "./snapshotGrid";
import { snapshotsOf, type TimelineSnapshots } from "./maps";

const shot = (extra: object = {}) => ({ heights: new Float32Array(0), owners: new Uint8Array(0), unders: new Float32Array(0), floors: new Float32Array(0), ...extra });
const result = { nx: 100, ny: 60, thickness: 12, snapshots: [shot(), shot({ nx: 60, ny: 100, thickness: 12, start: [0.2, 0] as [number, number] }), shot({ nx: 100, ny: 12, thickness: 60 })] };

describe("the grid of a snapshot", () => {
  it("is its own where it has one, the timeline's where it has not", () => {
    expect(snapshotGrid(result, 0)).toEqual({ nx: 100, ny: 60, thickness: 12, start: [0, 0] });
    expect(snapshotGrid(result, 1)).toEqual({ nx: 60, ny: 100, thickness: 12, start: [0.2, 0] });
    expect(snapshotGrid(result, 2)).toEqual({ nx: 100, ny: 12, thickness: 60, start: [0, 0] });
    expect(snapshotGrid(result, 9)).toEqual(firstGrid(result));
  });

  it("is told from the first lie's: after a quarter spin and on an edge", () => {
    expect([0, 1, 2].map((at) => isOtherGrid(result, at))).toEqual([false, true, true]);
  });
});

describe("the snapshots a core hands out", () => {
  const plain: TimelineSnapshots = { heights: () => new Float32Array([0]), owners: () => new Uint8Array([0]), unders: () => new Float32Array([0]), floors: () => new Float32Array([0]) };

  it("carry each one's own grid and thickness where the core says them", () => {
    const sizes = [[100, 60], [60, 100], [100, 12]];
    const thick = [12, 12, 60];
    const snapshots = snapshotsOf({ ...plain, gridSize: (at) => Uint32Array.from(sizes[at]), thicknessAsItLies: (at) => thick[at] }, 2);
    expect(snapshots.map((s) => [s.nx, s.ny, s.thickness])).toEqual([[100, 60, 12], [60, 100, 12], [100, 12, 60]]);
  });

  it("are as they were from a core that does not say them, or says none for a point", () => {
    expect(snapshotsOf(plain, 1).every((s) => s.nx === undefined && s.ny === undefined && s.thickness === undefined)).toBe(true);
    const none = snapshotsOf({ ...plain, gridSize: () => [], thicknessAsItLies: () => NaN }, 0);
    expect(none[0].nx).toBeUndefined();
    expect(none[0].thickness).toBeUndefined();
  });
});
