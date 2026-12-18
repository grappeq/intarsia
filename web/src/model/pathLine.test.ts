import { describe, expect, it } from "vitest";
import type { SimProblem } from "../core/types";
import { PIECE, pieceOfProblem, problemPieces } from "./pathLine";

/** A path of pieces: [x0, y0, z0, x1, y1, z1, rapid, tool, line]. */
const pathOf = (...pieces: number[][]): Float32Array => new Float32Array(pieces.flat());
const rapid = (line: number, from: [number, number, number], to: [number, number, number]): SimProblem => ({
  line,
  message: "A rapid move goes through the stock.",
  kind: "rapid",
  at: { from, to, tool: 1, x: to[0], y: to[1], stood: 0, bit: to[2] },
});

describe("the piece of the path that a problem is at", () => {
  const path = pathOf([0, 0, 5, 10, 0, 5, 1, 1, 3], [10, 0, 5, 10, 0, -2, 1, 1, 4], [10, 0, -2, 20, 0, -2, 0, 1, 5]);

  it("is the one piece of its line", () => {
    expect(PIECE).toBe(9);
    expect(pieceOfProblem(path, rapid(4, [10, 0, 5], [10, 0, -2]))).toBe(1);
    expect(pieceOfProblem(path, { line: 3, at: undefined })).toBe(0);
  });

  it("is none for a line the path does not have", () => {
    expect(pieceOfProblem(path, rapid(99, [0, 0, 0], [1, 1, 1]))).toBeNull();
    expect(pieceOfProblem(new Float32Array(0), rapid(4, [0, 0, 0], [1, 1, 1]))).toBeNull();
  });

  it("is told by the move's two ends where several pieces are of one line", () => {
    // A line of the file that the path splits in two: a rapid made of a climb and a run, both at line 7, and a cut at 7 too.
    const several = pathOf([0, 0, 0, 0, 0, 5, 1, 1, 7], [0, 0, 5, 30, 0, 5, 1, 1, 7], [30, 0, 5, 30, 0, -1, 1, 1, 7], [30, 0, -1, 31, 0, -1, 0, 1, 7]);
    expect(pieceOfProblem(several, rapid(7, [30, 0, 5], [30, 0, -1]))).toBe(2);
    expect(pieceOfProblem(several, rapid(7, [0, 0, 0], [0, 0, 5]))).toBe(0);
    // Single precision does not matter to a few micrometres.
    expect(pieceOfProblem(several, rapid(7, [30.003, 0, 5], [30, 0.002, -1.001]))).toBe(2);
    // With no ends given, the first rapid piece, and never the cut.
    expect(pieceOfProblem(several, { line: 7 })).toBe(0);
  });

  it("takes a piece that is not a rapid where the line has no rapid one", () => {
    expect(pieceOfProblem(path, { line: 5 })).toBe(2);
  });
});

describe("the pieces that are problems", () => {
  const path = pathOf([0, 0, 5, 10, 0, 5, 1, 1, 3], [10, 0, 5, 10, 0, -2, 1, 1, 4], [10, 0, 5, 12, 0, -2, 1, 1, 9]);

  it("are numbered by the rapid problems, in their order, and only those", () => {
    const other: SimProblem = { line: 3, message: "A cut goes below the board.", kind: "bottom" };
    const out = problemPieces(path, [other, rapid(9, [10, 0, 5], [12, 0, -2]), rapid(4, [10, 0, 5], [10, 0, -2])]);
    expect(out.map(({ n, piece }) => [n, piece])).toEqual([[1, 2], [2, 1]]);
  });

  it("leave out one the path has no piece for, and keep the numbers of the others", () => {
    const out = problemPieces(path, [rapid(77, [0, 0, 0], [0, 0, 0]), rapid(4, [10, 0, 5], [10, 0, -2])]);
    expect(out.map(({ n, piece }) => [n, piece])).toEqual([[2, 1]]);
  });

  it("are none where there is no problem", () => {
    expect(problemPieces(path, [])).toEqual([]);
  });
});
