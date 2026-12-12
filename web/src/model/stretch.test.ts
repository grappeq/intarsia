import { describe, expect, it } from "vitest";
import type { Ring } from "../core/types";
import { alongOf, distanceToStretch, inStretch, isPartialEdge, lineMiddle, stretchLength, stretchOf, stretchPoints, stretchTicks } from "./stretch";

// A 10 x 10 square, points 0 to 3 counter-clockwise: edge 0 along the bottom, 1 up the right, 2 along the top, 3 down the left.
const square: Ring = [[0, 0], [10, 0], [10, 10], [0, 10]];

describe("stretchPoints", () => {
  it("runs from the place of `from` along the points to the place of `to`", () => {
    expect(stretchPoints(square, { from: 0.5, to: 2.25 })).toEqual([[5, 0], [10, 0], [10, 10], [7.5, 10]]);
  });
  it("is one edge's part when both places are on it", () => {
    expect(stretchPoints(square, { from: 0.25, to: 0.75 })).toEqual([[2.5, 0], [7.5, 0]]);
  });
  it("runs round past the last point when `to` is before `from`", () => {
    expect(stretchPoints(square, { from: 3.5, to: 0.5 })).toEqual([[0, 5], [0, 0], [5, 0]]);
    expect(stretchOf(square, { from: 3.5, to: 0.5 }).length).toBeCloseTo(10);
  });
  it("is the whole ring, closed, when the two places are one", () => {
    expect(stretchOf(square, { from: 1, to: 1 }).length).toBeCloseTo(40);
  });
  it("keeps the point that is a place exactly on it once", () => {
    expect(stretchPoints(square, { from: 0, to: 2 })).toEqual([[0, 0], [10, 0], [10, 10]]);
  });
  it("has no points for a ring of one point", () => {
    expect(stretchPoints([[0, 0]], { from: 0, to: 0.5 })).toEqual([]);
  });
});

describe("stretchLength", () => {
  const feature = (along?: { from: number; to: number }) => ({ kind: "edge" as const, edge: { side: "outside" as const, width: 1, angle: 45, ...(along ? { along } : {}) } });
  it("is the length along the stretch of the shape's outer ring", () => {
    expect(stretchLength({ outer: square, feature: feature({ from: 0.5, to: 2.5 }) } as never)).toBeCloseTo(20);
  });
  it("is none for a bevel all the way round, or a shape that is no edge", () => {
    expect(stretchLength({ outer: square, feature: feature() } as never)).toBeUndefined();
    expect(alongOf({ kind: "area" })).toBeUndefined();
    expect(isPartialEdge(feature({ from: 0, to: 1 }))).toBe(true);
    expect(isPartialEdge(feature())).toBe(false);
  });
});

describe("lineMiddle and stretchTicks", () => {
  it("puts the middle half way along the length, not at the middle point", () => {
    expect(lineMiddle([[0, 0], [10, 0], [10, 10]])).toEqual([10, 0]);
    expect(lineMiddle([[0, 0], [2, 0], [2, 10]])).toEqual([2, 4]);
  });
  it("ticks each end square to the line", () => {
    expect(stretchTicks([[0, 0], [10, 0], [10, 10]], 1)).toEqual([[[0, -1], [0, 1]], [[9, 10], [11, 10]]]);
  });
  it("has no ticks for a line without length", () => {
    expect(stretchTicks([[1, 1], [1, 1]], 1)).toEqual([]);
  });
});

describe("distanceToStretch", () => {
  const along = { from: 0, to: 1.5 };
  it("measures a point beside the stretch", () => {
    expect(distanceToStretch(square, along, 5, -1)).toBeCloseTo(1);
    expect(distanceToStretch(square, along, 11, 5)).toBeCloseTo(1);
  });
  it("is infinite beside the rest of the ring", () => {
    expect(distanceToStretch(square, along, 5, 11)).toBe(Infinity);
    expect(distanceToStretch(square, along, -1, 5)).toBe(Infinity);
  });
  it("is infinite inside the ring away from the stretch, near it where the stretch is the nearest", () => {
    expect(distanceToStretch(square, along, 5, 8)).toBe(Infinity);
    expect(distanceToStretch(square, along, 5, 2)).toBeCloseTo(2);
  });
  it("counts the ends and a stretch that wraps", () => {
    expect(inStretch(along, 4, 1.5)).toBe(true);
    expect(inStretch(along, 4, 1.6)).toBe(false);
    expect(inStretch({ from: 3.5, to: 0.5 }, 4, 3.9)).toBe(true);
    expect(inStretch({ from: 3.5, to: 0.5 }, 4, 0.2)).toBe(true);
    expect(inStretch({ from: 3.5, to: 0.5 }, 4, 2)).toBe(false);
    expect(distanceToStretch(square, { from: 3.5, to: 0.5 }, -1, 8)).toBe(Infinity);
    expect(distanceToStretch(square, { from: 3.5, to: 0.5 }, 5, -1)).toBeCloseTo(1);
  });
});
