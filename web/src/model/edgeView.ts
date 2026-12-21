// An edge's own flat page, shown in place of the drawing while shapes are picked for a side that has an edge up: the material as it stands
// seen from above, its width and depth as it stands, and the part's shapes of that edge. What is worked out here is the page's size, how it
// is zoomed to the screen and what is said under it. Free of the window and of the core; `edgeViewCore.test.ts` holds the size against the
// core's `facePage`.

import type { Face, Ring } from "../core/types";
import { PAGE_LIE, sizeLying } from "./lie";
import { faceShort } from "./lie";

/** The page of an edge: the material stood on it, seen from above. `thickness` is how tall the material stands. */
export interface Page {
  width: number;
  depth: number;
  thickness: number;
}

/** The page of `face` for a material `size` large as it first lay (width, depth, thickness): the lie that stands it on that edge. */
export function pageOf(face: Face, size: readonly [number, number, number]): Page {
  const [width, depth, thickness] = sizeLying(PAGE_LIE[face], size);
  return { width, depth, thickness };
}

/** The part of the picture shown: the picture's own units are millimetres, Y down. */
export interface Frame {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** How much of the page's longer side is left round it: a thin edge is zoomed to fill the width, the page not touching the frame's edge. */
const MARGIN = 0.03;

/**
 * The frame that shows the whole page and no more of the stock than a margin round it. The picture is fitted to the screen by its width
 * where the page is wide and thin, as an edge usually is (110 wide, 10 deep), so that it fills the width and not the height.
 */
export function pageFrame(page: Pick<Page, "width" | "depth">): Frame {
  const pad = Math.max(page.width, page.depth) * MARGIN;
  return { x: -pad, y: -pad, w: page.width + 2 * pad, h: page.depth + 2 * pad };
}

/** A ring of the page as a path of the picture: Y up on the page, Y down in the picture, `depth` the page's. */
export function pagePath(rings: readonly Ring[], depth: number): string {
  const num = (n: number) => `${Math.round(n * 1000) / 1000 + 0}`;
  return rings.map((ring) => ring.map(([x, y], i) => `${i === 0 ? "M" : "L"}${num(x)} ${num(depth - y)}`).join("") + "Z").join("");
}

/** The one short line under the page: "Side 2: the front edge, from above as it stands. Drawing here comes later." */
export function pageNote(side: number, face: Face): string {
  return `Side ${side}: the ${faceShort(face)}, from above as it stands. Drawing here comes later.`;
}

/** Why Edit is greyed while an edge's page is shown: no drawing is made on it yet. */
export const EDIT_GREYED = "Drawing on an edge's page comes later";
