// The stock as it is drawn when it has an underside (after a turn over of the material): the grid work, free of the window and of
// three.js so that it can be tried. The top keeps the lowest of a block when the grid is thinned, as it always did; the underside
// keeps the highest of its block, so that a thin web is never drawn thicker than it is.

import { SLIVER, isHole } from "../components/holes";

/**
 * The underside thinned to the grid the stock is drawn on: `step` cells of the core's grid to a cell drawn, the highest of each
 * block. NaN cells (where the core says nothing) are left out; a block of nothing else is NaN. Null where there is no underside:
 * missing, or empty as before the first turn.
 */
export function thinUnderside(underside: Float32Array | undefined, nx: number, ny: number, step: number): Float32Array | null {
  if (!underside || underside.length !== nx * ny || underside.length === 0) return null;
  const dx = Math.ceil(nx / step);
  const dy = Math.ceil(ny / step);
  const out = new Float32Array(dx * dy).fill(NaN);
  for (let j = 0; j < dy; j++) {
    for (let i = 0; i < dx; i++) {
      let max = -Infinity;
      for (let jj = j * step; jj < Math.min(ny, (j + 1) * step); jj++) {
        for (let ii = i * step; ii < Math.min(nx, (i + 1) * step); ii++) {
          const u = underside[jj * nx + ii];
          if (u > max) max = u;
        }
      }
      if (max > -Infinity) out[j * dx + i] = max;
    }
  }
  return out;
}

/** Where the material ends below at cell `k`: the underside there, else the bottom of the board (`-thickness`) where it says nothing. */
export function footAt(under: Float32Array | null, k: number, thickness: number): number {
  if (!under) return -thickness;
  const u = under[k];
  return Number.isFinite(u) ? u : -thickness;
}

/**
 * Which cells are open: those whose `board` height is at or below the underside, so that no material is left between the sides.
 * Without an underside, as it always was: where the cut reaches the bottom of the board.
 */
export function openCells(board: ArrayLike<number>, under: Float32Array | null, thickness: number): Uint8Array {
  const open = new Uint8Array(board.length);
  for (let k = 0; k < board.length; k++) {
    const top = board[k];
    open[k] = under ? (Number.isFinite(top) && top <= footAt(under, k, thickness) + SLIVER ? 1 : 0) : isHole(top, thickness) ? 1 : 0;
  }
  return open;
}

/** An edge of the stock or the wall of a hole at a cell: from the top down to the underside there, never below the top. `[from, to]`. */
export function wallSpan(top: number, foot: number): [number, number] {
  return [Math.max(top, foot), foot];
}

/** The heights of the under surface, a cell each: the underside, or the bottom of the board where it says nothing. */
export function underHeights(under: Float32Array, thickness: number): Float32Array {
  return Float32Array.from(under, (_, k) => footAt(under, k, thickness));
}
