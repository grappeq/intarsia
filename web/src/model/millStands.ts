// Where the mill stands in the 3D view of a bar that a step turns in its cuts, and how thick it is. Free of the window and of three.js.
//
// The path is in the view's own frame (model/axisView.ts): Y is the file's, so the mill's middle is beside the axis on the side the moves
// have it, and over the axis where they slide there.

import type { BuildStats } from "../core/types";
import { PIECE } from "./pathLine";

/** How far up from its flat end the mill is drawn, mm. */
export const MILL_LONG = 26;

export interface MillStands {
  /** The middle of its flat end. */
  at: [number, number, number];
  radius: number;
  /** The radius of the ball at its tip, where it has one. */
  ball?: number;
  /** Where it widens to its shank, mm above its tip, and how wide that is. Missing where it does not. */
  shank?: { from: number; diameter: number };
}

/** The last cut of `path`, -1 where it has none. */
export function lastCutOf(path: ArrayLike<number>): number {
  let last = Math.floor(path.length / PIECE) - 1;
  while (last >= 0 && path[last * PIECE + 6] === 1) last--;
  return last;
}

/**
 * The mill of `path`: with `moves` null, where the last cut ends; else where the last of the first `moves` moves ends, and before the first
 * one where that begins. No higher than `ceiling`, as the path is drawn. Null where there is no cut, or `tools` does not have the move's tool.
 * `last`: the path's last cut, where it is known.
 */
export function millStands(path: Float32Array, tools: Pick<BuildStats["perTool"][number], "number" | "profile" | "shank">[], moves: number | null, ceiling = Infinity, last = lastCutOf(path)): MillStands | null {
  if (last < 0) return null;
  const piece = moves === null ? last : Math.max(Math.min(moves, path.length / PIECE) - 1, 0);
  const end = piece * PIECE + (moves === 0 ? 0 : 3);
  const tool = tools.find((t) => t.number === path[piece * PIECE + 7]);
  if (!tool) return null;
  const { radius, ball } = tool.profile;
  return { at: [path[end], path[end + 1], Math.min(path[end + 2], ceiling)], radius, ...(ball ? { ball } : {}), ...(tool.shank ? { shank: tool.shank } : {}) };
}
