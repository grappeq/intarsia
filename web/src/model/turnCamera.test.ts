import { describe, expect, it } from "vitest";
import { copyCamera, directionOf, openedCamera, shiftedCamera, stockCentre, swingCentreOffset, turnFitDistance } from "./turnCamera";
import { ALL_LIES, ARROW_MOVES, FIRST_LIE, moved, sizeLying } from "./lie";
import { liveSwingPose } from "../state/turnSwingLive";
import { viewDistance } from "./shown";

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

describe("the camera through a swing", () => {
  const arrows = Object.keys(ARROW_MOVES) as (keyof typeof ARROW_MOVES)[];

  it("moves by nothing at the start and by the centre's whole move at the end", () => {
    for (const arrow of arrows) {
      swingCentreOffset(FIRST_LIE, arrow, 0, STOCK).forEach((v) => expect(v).toBeCloseTo(0, 12));
      const c0 = sizeLying(FIRST_LIE, STOCK).map((v) => v / 2);
      const c1 = sizeLying(moved(FIRST_LIE, ARROW_MOVES[arrow]), STOCK).map((v) => v / 2);
      const end = swingCentreOffset(FIRST_LIE, arrow, 1, STOCK);
      end.forEach((v, i) => expect(v).toBeCloseTo(c1[i] - c0[i], 9));
    }
  });

  it("keeps every corner of the swinging stock within the fitted ball of the shifted target, from every lie by every arrow", () => {
    const radius = Math.hypot(...STOCK) / 2;
    for (const from of ALL_LIES) {
      const size = sizeLying(from, STOCK);
      const c0 = size.map((v) => v / 2);
      for (const arrow of arrows) {
        for (const t of [0, 0.25, 0.5, 0.75, 1]) {
          const pose = liveSwingPose({ from, arrow, t }, STOCK);
          const off = swingCentreOffset(from, arrow, t, STOCK);
          const target = c0.map((v, i) => v + off[i]);
          for (const x of [0, size[0]]) for (const y of [0, size[1]]) for (const z of [0, size[2]]) {
            const corner = [0, 1, 2].map((i) => pose.matrix[i][0] * x + pose.matrix[i][1] * y + pose.matrix[i][2] * z + pose.offset[i]);
            expect(dist(corner, target)).toBeLessThanOrEqual(radius + 1e-9);
          }
        }
      }
    }
  });

  it("holds the ball of the stock's diagonal at the fit distance in a wide short view and a tall narrow one", () => {
    const radius = Math.hypot(...STOCK) / 2;
    for (const aspect of [0.3, 0.6, 1, 1.5, 3, 6]) {
      const d = turnFitDistance(STOCK, 35, aspect);
      const vertical = (35 * Math.PI) / 360;
      const horizontal = Math.atan(Math.tan(vertical) * aspect);
      expect(d * Math.sin(vertical)).toBeGreaterThan(radius);
      expect(d * Math.sin(horizontal)).toBeGreaterThan(radius);
      expect(d).toBe(viewDistance(STOCK, 35, aspect));
    }
  });
});
