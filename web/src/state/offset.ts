// Offsetting shapes by a distance, as the page's Offset and an agent's
// shapes_offset do it: what the core is asked, and what is said of it. The
// core offsets; `addOffsets` in arrange.ts adds what it made.

import type { Design } from "../core/types";
import type { OffsetPiece } from "./arrange";
import { activeLayerOf } from "./layers";

/** The distance the page's Offset starts at, mm. */
export const OFFSET_DEFAULT = 2;

/** The shapes named that an offset is for, in the order named, and their areas: an open line has no inside and is left out, in `lines`. */
export function offsetAreas(design: Design, ids: number[]): { ids: number[]; areas: OffsetPiece[]; lines: number[] } {
  const out: { ids: number[]; areas: OffsetPiece[]; lines: number[] } = { ids: [], areas: [], lines: [] };
  for (const id of new Set(ids)) {
    const region = design.regions.find((r) => r.id === id);
    if (!region) continue;
    if (region.open) out.lines.push(id);
    else {
      out.ids.push(id);
      out.areas.push({ outer: region.outer, holes: region.holes });
    }
  }
  return out;
}

/** What the core is asked to offset by, in the drawing's millimetres, for `distance` mm on the stock: less than 0 inwards. */
export const offsetDelta = (design: Design, distance: number): number => distance / design.scale;

const mm = (v: number) => Math.round(Math.abs(v) * 1000) / 1000;

/**
 * The line the page says when an offset by `distance` (less than 0 inwards) leaves nothing of some of the `asked` shapes:
 * null when something came of each.
 */
export function nothingLeftLine(asked: number, vanished: number, distance: number): string | null {
  if (vanished === 0) return null;
  const at = `${mm(distance)} mm ${distance < 0 ? "in" : "out"}`;
  if (vanished === asked) return asked === 1 ? `Nothing is left of the shape ${at}.` : `Nothing is left of the ${asked} shapes ${at}.`;
  return `Nothing is left of ${vanished} of the ${asked} shapes ${at}.`;
}

/**
 * The layer the new shapes go on: the one drawn on, `wanted` where it can be, as for a shape drawn by hand. Or, where that layer is
 * hidden or locked, why nothing is put on it, in the words the drawing tools use.
 */
export function offsetLayer(design: Design, wanted: number | null): { layer: number } | { refused: string } {
  const onto = activeLayerOf(design, wanted);
  if (onto.hidden || onto.locked)
    return { refused: `The layer "${onto.name}" is ${onto.hidden ? "hidden" : "locked"}. Choose another layer to draw on, or ${onto.hidden ? "show" : "unlock"} it.` };
  return { layer: onto.id };
}
