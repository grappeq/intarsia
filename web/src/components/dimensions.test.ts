import { describe, expect, it } from "vitest";
import type { Built } from "../core/types";
import { dimensionMarks, edgeMarks, pathReach, radiusAt, surfaceHit } from "./dimensions";

function built(change: Partial<Built>): Built {
  return {
    part: "plug",
    stock: { width: 100, height: 80, thickness: 10, through: 0 },
    cuttable: [],
    flatFit: null,
    narrow: [],
    fileName: "",
    gcode: "",
    stats: { lines: 0, cuttingLength: 0, minutes: 0, tools: [], toolChanges: 0, toolChangeMinutes: 0, perTool: [] },
    before: [],
    warnings: [],
    notes: [],
    piece: null,
    cutWidth: null,
    shapes: null,
    ...change,
  };
}

describe("dimensionMarks", () => {
  it("always gives the board's three sizes", () => {
    const { marks, outlines } = dimensionMarks(built({}));
    expect(marks.map((m) => m.text)).toEqual(["X 100", "Y 80", "10 thick"]);
    expect(outlines).toEqual([]);
  });

  it("gives a plug blank's margin once when it is the same all round", () => {
    const { marks, outlines } = dimensionMarks(built({ shapes: [8, 8, 92, 72] }));
    expect(marks.slice(3).map((m) => m.text)).toEqual(["blank beyond 8", "blank beyond 8"]);
    expect(outlines).toEqual([{ rect: [8, 8, 92, 72], text: "shapes 84 × 64", labelInside: true }]);
  });

  it("gives every distance to the edge of a base board when they differ", () => {
    const { marks } = dimensionMarks(built({ part: "pocket", shapes: [10, 20, 70, 75] }));
    expect(marks.slice(3).map((m) => m.text)).toEqual(["10 to edge", "20 to edge", "30 to edge", "5 to edge"]);
  });

  it("says when the shapes of a base board lie over its edge", () => {
    const { marks } = dimensionMarks(built({ part: "pocket", shapes: [-10, -10, 70, 75] }));
    expect(marks.slice(3).map((m) => m.text)).toEqual(["10 over edge", "10 over edge", "30 to edge", "5 to edge"]);
  });

  it("measures a cut-out plug's border, cut and margin from the plug", () => {
    const { marks, outlines } = dimensionMarks(built({ piece: [9, 9, 91, 71], cutWidth: 3.175, shapes: [15, 15, 85, 65] }));
    expect(marks.slice(3).map((m) => m.text)).toEqual(["border 9", "blank beyond 6", "cut 3.175"]);
    expect(outlines.map((o) => o.text)).toEqual(["plug 82 × 62", "shapes 70 × 50"]);
    // The cut lies just outside the plug, below the middle of the shapes.
    expect(marks[5].a).toEqual([50, 9 - 3.175, 0]);
    expect(marks[5].b).toEqual([50, 9, 0]);
  });
});

describe("pathReach and edgeMarks", () => {
  // x0 y0 z0 x1 y1 z1 rapid tool line: a rapid from the corner, a plunge, two cuts, and a rapid away.
  const path = new Float32Array([
    0, 0, 5, 20, 30, 5, 1, 1, 1,
    20, 30, 5, 20, 30, -2, 0, 1, 2,
    20, 30, -2, 70, 30, -2, 0, 1, 3,
    70, 30, -2, 70, 55, -2, 0, 1, 4,
    70, 55, 5, 100, 80, 5, 1, 1, 5,
  ]);
  const stock = { width: 100, height: 80 };

  it("measures from each edge to the closest cutting move, where it is", () => {
    const marks = edgeMarks(stock, pathReach(path));
    expect(marks.map((m) => m.text)).toEqual(["cut 20 to edge", "cut 30 to edge", "cut 30 to edge", "cut 25 to edge"]);
    expect([marks[0].a, marks[0].b]).toEqual([[0, 30, 0], [20, 30, 0]]);
    expect([marks[2].a, marks[2].b]).toEqual([[70, 30, 0], [100, 30, 0]]);
    expect([marks[3].a, marks[3].b]).toEqual([[70, 55, 0], [70, 80, 0]]);
  });

  it("counts only the moves it is given, and no moves in the air", () => {
    expect(pathReach(path, [], 1)).toBeNull();
    expect(edgeMarks(stock, pathReach(path, [], 1))).toEqual([]);
    // Up to the first cut: the tool has not gone up the board yet.
    expect(edgeMarks(stock, pathReach(path, [], 3)).map((m) => m.text)).toEqual(["cut 20 to edge", "cut 30 to edge", "cut 30 to edge", "cut 50 to edge"]);
  });

  it("measures to the tools' edges, as wide as each is at the board's top", () => {
    const flat = { radius: 1.5, tipRadius: 1.5, slope: 0, round: 0 };
    // A 90° V-bit of 10 mm with a point: 2 mm deep it is 2 mm wide each way.
    const vee = { radius: 5, tipRadius: 0, slope: 1, round: 0 };
    expect(edgeMarks(stock, pathReach(path, [{ number: 1, profile: flat }])).map((m) => m.text)).toEqual([
      "cut 18.5 to edge",
      "cut 28.5 to edge",
      "cut 28.5 to edge",
      "cut 23.5 to edge",
    ]);
    const marks = edgeMarks(stock, pathReach(path, [{ number: 1, profile: vee }]));
    expect(marks.map((m) => m.text)).toEqual(["cut 18 to edge", "cut 28 to edge", "cut 28 to edge", "cut 23 to edge"]);
    expect([marks[0].a, marks[0].b]).toEqual([[0, 30, 0], [18, 30, 0]]);
  });

  it("knows how wide a ball end mill and a tapered ball are at a depth", () => {
    // A Ø3 ball: 0.5 mm deep it cuts sqrt(0.5 × 2.5) from its axis, not its whole radius.
    const ball = { radius: 1.5, tipRadius: 1.5, slope: 0, round: 0, ball: 1.5 };
    expect(radiusAt(ball, 0)).toBe(0);
    expect(radiusAt(ball, 0.5)).toBeCloseTo(Math.sqrt(1.25), 9);
    expect(radiusAt(ball, 1.5)).toBeCloseTo(1.5, 9);
    expect(radiusAt(ball, 4)).toBe(1.5);
    // A tapered ball, R0.25 at 30° included in Ø3.175, as the core's profile gives it:
    // the ball ends at R cos 15°, R (1 - sin 15°) up, and the cone goes on from there.
    const half = (15 * Math.PI) / 180;
    const taper = { radius: 1.5875, tipRadius: 0.25 * Math.cos(half), slope: 1 / Math.tan(half), round: 0, ball: 0.25 };
    const joint = 0.25 * (1 - Math.sin(half));
    expect(radiusAt(taper, 0.1)).toBeCloseTo(Math.sqrt(0.1 * 0.4), 9);
    expect(radiusAt(taper, joint)).toBeCloseTo(taper.tipRadius, 9);
    expect(radiusAt(taper, 2)).toBeCloseTo(taper.tipRadius + (2 - joint) * Math.tan(half), 9);
    expect(radiusAt(taper, 30)).toBe(1.5875);
  });

  it("knows how wide each kind of tool is at a depth", () => {
    const vee = { radius: 3, tipRadius: 0.1, slope: 1, round: 0 };
    expect(radiusAt(vee, 0)).toBeCloseTo(0.1);
    expect(radiusAt(vee, 1)).toBeCloseTo(1.1);
    expect(radiusAt(vee, 9)).toBe(3);
    expect(radiusAt(vee, -2)).toBeCloseTo(0.1);
    // A corner-rounding bit: a 1 mm tip and a 2 mm quarter circle.
    const round = { radius: 3, tipRadius: 1, slope: 0, round: 2 };
    expect(radiusAt(round, 0)).toBeCloseTo(1);
    expect(radiusAt(round, 2)).toBeCloseTo(3);
    expect(radiusAt(round, 5)).toBe(3);
  });

  it("says nothing of an edge the cut reaches or crosses", () => {
    const over = new Float32Array([-3, 40, -1, 100, 40, -1, 0, 1, 1]);
    expect(edgeMarks(stock, pathReach(over)).map((m) => m.text)).toEqual(["cut 40 to edge", "cut 40 to edge"]);
  });
});

describe("surfaceHit", () => {
  // A 10 x 10 mm board in 1 mm cells with a 2 mm deep pocket over x 4..6, y 4..6.
  const heights = new Float32Array(100);
  for (let iy = 4; iy < 6; iy++) for (let ix = 4; ix < 6; ix++) heights[iy * 10 + ix] = -2;
  const map = { nx: 10, ny: 10, cell: 1, heights };

  it("reads the surface straight down", () => {
    expect(surfaceHit(map, [2.5, 3.5, 50], [0, 0, -1])).toEqual({ x: 2.5, y: 3.5, z: 0 });
    expect(surfaceHit(map, [5, 5, 50], [0, 0, -1])).toEqual({ x: 5, y: 5, z: -2 });
  });

  it("finds where a slanted ray lands", () => {
    // From the front and above, aimed at (5, 1, 0).
    const hit = surfaceHit(map, [5, -9, 10], [0, 1, -1])!;
    expect(hit.x).toBeCloseTo(5, 6);
    expect(hit.y).toBeCloseTo(1, 2);
    expect(hit.z).toBe(0);
  });

  it("looks into a pocket past its near rim", () => {
    // Steep enough to clear the rim at y = 4 and land on the floor.
    const floor = surfaceHit(map, [5, 3.6, 2], [0, 1, -2])!;
    expect(floor.z).toBe(-2);
    expect(floor.y).toBeCloseTo(5.6, 2);
    // Shallower, the ray crosses the pocket and meets its far wall, where the surface is the board's top.
    const wall = surfaceHit(map, [5, 2.5, 2], [0, 1, -1])!;
    expect(wall.y).toBeCloseTo(6, 2);
    expect(wall.z).toBe(0);
    // Shallower still, it lands on the board before the pocket.
    expect(surfaceHit(map, [5, 1, 2], [0, 1, -1])!.y).toBeCloseTo(3, 2);
  });

  it("misses beside the board, looking away, and through a side", () => {
    expect(surfaceHit(map, [20, 5, 50], [0, 0, -1])).toBeNull();
    expect(surfaceHit(map, [5, 5, 50], [0, 0, 1])).toBeNull();
    expect(surfaceHit(map, [5, -9, 10], [0, -1, -1])).toBeNull();
    expect(surfaceHit(map, [5, -5, -1], [0, 1, 0])).toBeNull();
  });
});
