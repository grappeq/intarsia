import { describe, expect, it } from "vitest";
import { copyCamera, directionOf, openedCamera, shiftedCamera, stockCentre, turnFitDistance } from "./turnCamera";
import { ARROW_MOVES, FIRST_LIE, moved, sizeLying } from "./lie";

const STOCK: [number, number, number] = [110, 70, 10];
const dist = (a: number[], b: number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

describe("the camera of an open turn", () => {
  it("stands at one distance for every lie, holding the whole diagonal about the centre", () => {
    const d = turnFitDistance(STOCK, 35, 1.5);
    const radius = Math.hypot(...STOCK) / 2;
    // The ball of that radius is inside the narrower angle, so no corner of the stock leaves the frame in any lie.
    const narrow = Math.min((35 * Math.PI) / 360, Math.atan(Math.tan((35 * Math.PI) / 360) * 1.5));
    expect(d).toBeGreaterThanOrEqual(radius / Math.sin(narrow));
    for (const arrow of Object.keys(ARROW_MOVES) as (keyof typeof ARROW_MOVES)[]) {
      const lying = sizeLying(moved(FIRST_LIE, ARROW_MOVES[arrow]), STOCK);
      expect(turnFitDistance(lying, 35, 1.5)).toBeCloseTo(d, 9);
    }
  });

  it("opens from the direction kept, at the fit distance, about the stock's centre", () => {
    const kept = { position: [100, -50, 40] as [number, number, number], target: [5, 5, 5] as [number, number, number] };
    const cam = openedCamera(kept, STOCK, 35, 1, [0, -1, 0]);
    expect(cam.target).toEqual(stockCentre(STOCK));
    expect(dist(cam.position, cam.target)).toBeCloseTo(turnFitDistance(STOCK, 35, 1), 9);
    const dir = directionOf(kept)!;
    const now = directionOf(cam)!;
    now.forEach((v, i) => expect(v).toBeCloseTo(dir[i], 9));
  });

  it("opens from the fallback direction where nothing was kept", () => {
    const cam = openedCamera(undefined, STOCK, 35, 1, [0, -1, 0]);
    expect(directionOf(cam)).toEqual([0, -1, 0]);
  });

  it("keeps the user's direction and distance on a click, and only moves the target", () => {
    const cam = { position: [10, -80, 60] as [number, number, number], target: [55, 35, 5] as [number, number, number] };
    const next = shiftedCamera(cam, [35, 55, 5]);
    expect(next.target).toEqual([35, 55, 5]);
    expect(dist(next.position, next.target)).toBeCloseTo(dist(cam.position, cam.target), 9);
    expect(next.position).toEqual([-10, -60, 60]);
  });

  it("copies the kept camera, so that moving on does not change it", () => {
    const kept = { position: [1, 2, 3] as [number, number, number], target: [4, 5, 6] as [number, number, number] };
    const copy = copyCamera(kept);
    kept.position[0] = 99;
    expect(copy.position).toEqual([1, 2, 3]);
    expect(copyCamera(undefined)).toEqual({});
  });
});
