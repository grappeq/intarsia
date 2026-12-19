import { describe, expect, it } from "vitest";
import { drawnFeet, footAt, openCells, thinBlocks, thinUnderside, underHeights, wallSpan } from "./underside";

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

describe("the blocks of a coarse display step", () => {
  // Two blocks of two cells, the underside at -1.5 everywhere, the board 4 thick.
  const under = new Float32Array([-1.5, -1.5, -1.5, -1.5]);

  it("are open only where a cell of them is open, though the lowest top is below the highest underside", () => {
    // Block 0: -3 (open) and -0.5 (a web 1 thick). Block 1: -1.2 and -0.4: webs, none open.
    const blocks = thinBlocks([-3, -0.5, -1.2, -0.4], under, 4, 1, 2, 4)!;
    expect(Array.from(blocks.open)).toEqual([1, 0]);
    expect(blocks.least[1]).toBeCloseTo(0.3);
    // Cell 0 is 0.5 over its underside (-1.5), cell 1 is 0.1 over its own (-0.2): the old rule compared the lowest top, -1.0, with
    // the highest underside, -0.2, and opened the block; no cell is open.
    const high = new Float32Array([-1.5, -0.2, -1.5, -1.5]);
    const mixed = thinBlocks([-1.0, -0.1, -1.2, -1.2], high, 4, 1, 2, 4)!;
    expect(Array.from(mixed.open)).toEqual([0, 0]);
    expect(mixed.least[0]).toBeCloseTo(0.1);
  });

  it("are drawn with the least thickness of any cell, so that a thin web is not drawn thicker", () => {
    const high = new Float32Array([-1.5, -0.2, -1.5, -1.5]);
    const blocks = thinBlocks([-1.0, -0.1, -1.2, -1.2], high, 4, 1, 2, 4)!;
    // The top is the lowest of the block, -1.0; the foot that top less 0.1.
    const feet = drawnFeet([-1.0, -1.2], new Float32Array([-0.2, -1.5]), blocks);
    expect(feet[0]).toBeCloseTo(-1.1);
    expect(feet[1]).toBeCloseTo(-1.2 - 0.3);
    // An open block keeps the highest underside, as before.
    const opened = thinBlocks([-3, -0.5, -1.2, -0.4], under, 4, 1, 2, 4)!;
    expect(drawnFeet([-3, -1.2], new Float32Array([-1.5, -1.5]), opened)[0]).toBe(-1.5);
  });

  it("take a cell the core says nothing of as bottomed on the board's bottom, and skip cells with no height", () => {
    const blocks = thinBlocks([-2, NaN], new Float32Array([NaN, -1]), 2, 1, 2, 4)!;
    expect(blocks.open[0]).toBe(0);
    expect(blocks.least[0]).toBeCloseTo(2);
    expect(thinBlocks([NaN, NaN], new Float32Array([-1, -1]), 2, 1, 2, 4)!.least[0]).toBeNaN();
  });

  it("are none without an underside", () => {
    expect(thinBlocks([0, 0], undefined, 2, 1, 2, 4)).toBeNull();
    expect(thinBlocks([0, 0, 0], new Float32Array([-1, -1]), 2, 1, 2, 4)).toBeNull();
  });
});
