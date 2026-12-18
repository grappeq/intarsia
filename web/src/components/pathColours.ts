// The colours of the tool path in the 3D view: one for each tool, in the order the file loads them, and one for the moves in the
// air. Each is chosen to stand out from the stock it is drawn over: where the usual one is too near the stock's colour, a stand-in
// is taken. Nothing here touches the window.

import { deltaE } from "../util/colour";

/** Colours of the cutting moves, by the order the tools are loaded. */
export const TOOL_COLORS = ["#1f6f8b", "#7a3fb0", "#1d8a4c", "#c2188b"] as const;
/** The colour of the moves in the air. */
export const RAPID_COLOR = "#c0392b";
/** The colour of the rapid moves through material, drawn over the whole path: a red the moves in the air do not have. */
export const PROBLEM_COLOR = "#ff1744";
/** What stands in for a colour too near the stock's, in turn: an orange, a bright blue, a dark grey, a white. None is one of the usual. */
export const PATH_STAND_INS = ["#e07b00", "#0a7cff", "#3a3a3a", "#f4f4f4"] as const;
/** How far a path's colour is from the stock's at least, as ΔE in Lab, where a colour that far is to be had. */
export const PATH_APART = 20;

/** The nearest any of `others` is to `c`, as ΔE (infinite with none). */
function nearest(c: string, others: readonly string[]): number {
  return others.reduce((least, o) => Math.min(least, deltaE(c, o)), Infinity);
}

/** Of `candidates`, the first that is at least `PATH_APART` from every one of `others`, else the one farthest from its nearest. */
function farEnough(candidates: readonly string[], others: readonly string[]): string {
  const far = candidates.find((c) => nearest(c, others) >= PATH_APART);
  if (far !== undefined) return far;
  return candidates.reduce((best, c) => (nearest(c, others) > nearest(best, others) ? c : best));
}

/**
 * The tools' colours over a stock of `stock`, in the order of `TOOL_COLORS`: each the usual one where it is far enough from the
 * stock, else the first stand-in that is, and that is far enough from the other tools' and no other tool has; the farthest of
 * those left where none is.
 */
export function toolColors(stock: string): string[] {
  const out: string[] = [...TOOL_COLORS];
  for (const [i, usual] of TOOL_COLORS.entries()) {
    if (deltaE(usual, stock) >= PATH_APART) continue;
    const others = [stock, ...out.filter((_, j) => j !== i)];
    const free = PATH_STAND_INS.filter((c) => !out.includes(c));
    out[i] = farEnough([...free, usual], others);
  }
  return out;
}

/** The colour of the moves of the tool loaded `index`th (from 0), over a stock of `stock`. */
export function toolColor(index: number, stock: string): string {
  const colours = toolColors(stock);
  return colours[index % colours.length];
}

/**
 * The colour of the moves in the air over a stock of `stock`: the usual red, or the first stand-in far enough from the stock
 * and from every tool's colour there (`toolColors`).
 */
export function rapidColor(stock: string): string {
  return farEnough([RAPID_COLOR, ...PATH_STAND_INS], [stock, ...toolColors(stock)]);
}
