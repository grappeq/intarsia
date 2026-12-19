import { describe, expect, it } from "vitest";
import { footAt, openCells, thinUnderside, underHeights, wallSpan } from "./underside";

describe("the underside thinned for display", () => {
  it("keeps the highest of each block, so that a thin web is never drawn thicker than it is", () => {
    // 4 by 2 cells, 2 to a block: [ -4 -1 | -4 -4 ] over [ -4 -4 | -3 -4 ].
    const grid = new Float32Array([-4, -1, -4, -4, -4, -4, -3, -4]);
    const out = thinUnderside(grid, 4, 2, 2)!;
    expect(Array.from(out)).toEqual([-1, -3]);
  });

  it("leaves out cells that say nothing, and is NaN where a block has nothing", () => {
    const grid = new Float32Array([NaN, -2, NaN, NaN]);
    const out = thinUnderside(grid, 4, 1, 2)!;
    expect(out[0]).toBe(-2);
    expect(out[1]).toBeNaN();
  });

  it("takes a last block that is short", () => {
    const out = thinUnderside(new Float32Array([-4, -4, -1]), 3, 1, 2)!;
    expect(Array.from(out)).toEqual([-4, -1]);
  });

  it("is null where there is none: missing, empty, or not of the grid", () => {
    expect(thinUnderside(undefined, 2, 2, 1)).toBeNull();
    expect(thinUnderside(new Float32Array(0), 2, 2, 1)).toBeNull();
    expect(thinUnderside(new Float32Array(3), 2, 2, 1)).toBeNull();
  });
});

describe("where the foot of the material is", () => {
  it("is the underside, or the bottom of the board without one or where it says nothing", () => {
    const under = new Float32Array([-1, NaN]);
    expect(footAt(under, 0, 4)).toBe(-1);
    expect(footAt(under, 1, 4)).toBe(-4);
    expect(footAt(null, 0, 4)).toBe(-4);
  });

  it("gives the heights of the under surface whole", () => {
    expect(Array.from(underHeights(new Float32Array([-1, NaN, -4]), 4))).toEqual([-1, -4, -4]);
  });
});

describe("the open cells", () => {
  it("are, without an underside, where the cut reaches the bottom of the board, as before", () => {
    expect(Array.from(openCells([0, -2, -4, -3.9995], null, 4))).toEqual([0, 0, 1, 1]);
  });

  it("are, with one, where the top is at or below it", () => {
    const under = new Float32Array([-4, -1.5, -1.5, -1.5]);
    // Over an uncut underside: a floor. Below the underside: open. At it: open. Above it: a web.
    expect(Array.from(openCells([-2, -2, -1.5, -0.4], under, 4))).toEqual([0, 1, 1, 0]);
    expect(Array.from(openCells([-4, -1.6, -3, -1.4], under, 4))).toEqual([1, 1, 1, 0]);
  });

  it("take a cell the core says nothing of as bottomed on the board's bottom", () => {
    expect(Array.from(openCells([-3.9999, -3], new Float32Array([NaN, NaN]), 4))).toEqual([1, 0]);
  });
});

describe("a wall", () => {
  it("runs from the top down to the underside, and has no height where the top is at it", () => {
    expect(wallSpan(0, -1.5)).toEqual([0, -1.5]);
    expect(wallSpan(-2, -1.5)).toEqual([-1.5, -1.5]);
  });
});
