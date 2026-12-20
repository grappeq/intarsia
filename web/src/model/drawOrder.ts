// The order a layer's shapes are drawn in. Largest first, so that a shape inside another stays on top and can be clicked; but a part's
// edge shapes (bevels, roundings, plain edges) are drawn over the slopes of the same part, since a bevel's ring is about the outline's
// size and the slope of its faces is capped just under it, and the slope's fill and hatch would otherwise cover the bevel's line.
// Free of the window, so that it can be tested.

import type { Feature } from "../core/types";

type Drawn = { depth: number; area: number; part?: number; feature?: Pick<Feature, "kind"> };

const isEdge = (s: Drawn) => s.feature?.kind === "edge";
const isSlope = (s: Drawn) => s.feature?.kind === "surface";

/** The shapes in the order they are drawn: the bottom layer first, within a layer the largest first, a part's edges after its slopes of the same layer. */
export function drawOrder<T extends Drawn>(shapes: readonly T[]): T[] {
  const out = [...shapes].sort((a, b) => b.depth - a.depth || b.area - a.area);
  for (const edge of out.filter(isEdge)) {
    let last = -1;
    out.forEach((s, i) => {
      if (isSlope(s) && s.part === edge.part && s.depth === edge.depth) last = i;
    });
    const at = out.indexOf(edge);
    if (last > at) {
      out.splice(at, 1);
      out.splice(last, 0, edge);
    }
  }
  return out;
}
