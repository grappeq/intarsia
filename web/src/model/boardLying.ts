// How large the board of the stock's preview is at a point of the list, and what tells one lie of it from another. Free of the window
// and of the core.

import { FIRST_LIE, lieKey, sizeLying } from "./lie";
import { lieOf } from "./lying";
import { isSlantRotation, sizeSaid } from "./slant";

type Rotation = readonly (readonly number[])[] | undefined;
type Size = readonly [number, number, number];

/**
 * Width and depth of the board as the material lies by `rotation`, `stock` its size as it first lay. At a slant the page's arithmetic has
 * no lie for it, and the size is the one the core says with the timeline (`said`), made with the drawing.
 */
export function boardSize(rotation: Rotation, said: Size | undefined, stock: Size): [number, number] {
  const slant = isSlantRotation(rotation) ? sizeSaid(said) : null;
  const [width, depth] = slant ?? sizeLying(lieOf(rotation) ?? FIRST_LIE, stock);
  return [width, depth];
}

/** A text that changes with how the material lies, a slant too: what a view is fitted anew by. */
export const lieShownKey = (rotation: Rotation): string => (isSlantRotation(rotation) ? rotation!.flat().join(",") : lieKey(lieOf(rotation)));
