// Which piece of the drawn tool path a problem of the simulation is: by the line of the file it is at, and where several pieces
// are of one line, by the move's two ends. Free of the window and of three.js, so that it can be tested.

import type { SimProblem } from "../core/types";

/** Numbers per straight piece of the tool path: x0 y0 z0 x1 y1 z1 rapid tool line. */
export const PIECE = 9;

/** How far apart a piece's ends and a move's are, mm: the larger of the two ends' distances. */
function apart(path: Float32Array, i: number, from: readonly number[], to: readonly number[]): number {
  const gap = (o: number, p: readonly number[]) => Math.hypot(path[i + o] - p[0], path[i + o + 1] - p[1], path[i + o + 2] - p[2]);
  return Math.max(gap(0, from), gap(3, to));
}

/**
 * The index of the piece of `path` (its place in the list of pieces, not of numbers) that a problem is at: of the pieces of its
 * line, the rapid one; where several are, the one whose ends are nearest the move's own (`at.from`, `at.to`) or, with none given, the
 * first. Null where the path has no piece of that line.
 */
export function pieceOfProblem(path: Float32Array, problem: Pick<SimProblem, "line" | "at">): number | null {
  const pieces: number[] = [];
  for (let i = 0; i < path.length; i += PIECE) if (path[i + 8] === problem.line) pieces.push(i / PIECE);
  const rapids = pieces.filter((p) => path[p * PIECE + 6] === 1);
  const of = rapids.length > 0 ? rapids : pieces;
  if (of.length === 0) return null;
  const { at } = problem;
  if (of.length === 1 || !at) return of[0];
  let best = of[0];
  let least = Infinity;
  for (const p of of) {
    const gap = apart(path, p * PIECE, at.from, at.to);
    if (gap < least - 1e-9) {
      least = gap;
      best = p;
    }
  }
  return best;
}

/** A rapid move through material in the path: its number among the rapid problems (from 1) and its piece. */
export interface ProblemPiece {
  n: number;
  piece: number;
  problem: SimProblem;
}

/** The pieces of `path` that are rapid moves through material, in the order of the problems; one a path has no piece for is left out. */
export function problemPieces(path: Float32Array, problems: readonly SimProblem[]): ProblemPiece[] {
  const out: ProblemPiece[] = [];
  let n = 0;
  for (const problem of problems) {
    if (problem.kind !== "rapid") continue;
    n++;
    const piece = pieceOfProblem(path, problem);
    if (piece !== null) out.push({ n, piece, problem });
  }
  return out;
}
