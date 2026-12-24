import { describe, expect, it } from "vitest";
import { placeHandles } from "./handlePlaces";
import { overlaps, type Rect } from "./rect";
import { handleAt, ringFrame, type Spot } from "./turnAngles";
import type { Axis, V3 } from "./turnRings";

const AXES: Axis[] = ["x", "y", "z"];
const NONE = { x: 0, y: 0, z: 0 };
const EYE: V3 = [0, 0, 1];
const REACH = 15;

/** The handles of the flat drawing about `pivot`, px with Y down, for a view `inside`. */
function place(pivot: Spot, inside: Rect, blocked: Rect[] = [], radius = 60, prefer = NONE) {
  const spot = (axis: Axis, degrees: number, r: number): Spot => {
    const { point } = handleAt(ringFrame(axis, EYE), degrees);
    return [pivot[0] + r * point[0], pivot[1] - r * point[1]];
  };
  const places = placeHandles({ axes: AXES, prefer, radius, dot: pivot, spot, inside, blocked, reach: REACH });
  return { places, spots: AXES.map((axis) => spot(axis, places[axis].degrees, places[axis].radius)) };
}

function holds(pivot: Spot, spots: Spot[], inside: Rect, blocked: Rect[] = []) {
  for (const [x, y] of spots) {
    expect(x >= inside[0] + REACH && x <= inside[2] - REACH && y >= inside[1] + REACH && y <= inside[3] - REACH, `${x},${y} in view`).toBe(true);
    for (const [x0, y0, x1, y1] of blocked) expect(x < x0 - REACH || x > x1 + REACH || y < y0 - REACH || y > y1 + REACH, `${x},${y} clear`).toBe(true);
  }
  const all = [pivot, ...spots];
  for (let i = 0; i < all.length; i++) for (let k = i + 1; k < all.length; k++) expect(Math.hypot(all[i][0] - all[k][0], all[i][1] - all[k][1])).toBeGreaterThanOrEqual(2 * REACH - 1e-9);
}

describe("where the handles lie", () => {
  it("is where they were let go while there is room", () => {
    const { places } = place([300, 200], [0, 0, 600, 400]);
    expect(AXES.map((axis) => places[axis])).toEqual(AXES.map(() => ({ degrees: 0, radius: 60 })));
  });

  it("is within the view for a part at its corner, on the same rings", () => {
    const pivot: Spot = [25, 375];
    const inside: Rect = [0, 0, 600, 400];
    const { places, spots } = place(pivot, inside);
    holds(pivot, spots, inside);
    expect(AXES.map((axis) => places[axis].radius)).toEqual([60, 60, 60]);
  });

  it("is clear of the floating buttons, at a phone's width too", () => {
    const pivot: Spot = [20, 300];
    const inside: Rect = [0, 0, 360, 350];
    const blocked: Rect[] = [[0, 0, 240, 230], [260, 0, 360, 28], [0, 325, 340, 350]];
    const { spots } = place(pivot, inside, blocked);
    holds(pivot, spots, inside, blocked);
  });

  it("is on a wider ring where the point turned about lies under a panel", () => {
    const pivot: Spot = [200, 250];
    const inside: Rect = [0, 0, 600, 500];
    const blocked: Rect[] = [[0, 0, 250, 280]];
    const { places, spots } = place(pivot, inside, blocked, 50);
    holds(pivot, spots, inside, blocked);
    expect(places.y.radius).toBeGreaterThan(50);
  });

  it("is on a smaller ring where the full one runs past the view all round", () => {
    const pivot: Spot = [100, 100];
    const inside: Rect = [0, 0, 200, 200];
    const { places, spots } = place(pivot, inside, [], 400);
    holds(pivot, spots, inside);
    // The two lines reach in along themselves; the circle cannot.
    expect(places.z.radius).toBeLessThan(400);
    expect([places.x.radius, places.y.radius]).toEqual([400, 400]);
  });

  it("is not at the end of a line, where a drag would turn nothing", () => {
    const { places } = place([300, 200], [0, 0, 600, 400]);
    for (const axis of ["x", "y"] as const) {
      const { tangent } = handleAt(ringFrame(axis, EYE), places[axis].degrees);
      expect(Math.hypot(tangent[0], tangent[1])).toBeGreaterThanOrEqual(0.35);
    }
  });
});

describe("two boxes", () => {
  it("lie over one another only where they share some of the view", () => {
    expect(overlaps([0, 0, 10, 10], [5, 5, 20, 20])).toBe(true);
    expect(overlaps([0, 0, 10, 10], [10, 0, 20, 10])).toBe(false);
  });
});
