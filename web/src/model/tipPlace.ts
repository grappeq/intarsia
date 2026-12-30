// Where a help card is placed against the window, so that it covers neither its own "?" nor the window's edges. Free of the window.

/** How near the window's edges a card may come, and how far it stands from its mark. */
export const EDGE = 8;
const GAP = 6;

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface Placed {
  left: number;
  top: number;
  /** Where the card does not fit whole, how high it may be: it scrolls. */
  maxHeight?: number;
}

/**
 * Under the mark where there is room, above it where there is not; never off the window's sides. A card that fits neither way goes
 * beside the mark where there is room there (`beside`), and else into the larger of the two, no higher than that.
 */
export function placeCard(mark: Box, card: { width: number; height: number }, win: { width: number; height: number }, beside = false): Placed {
  const clampX = (x: number) => Math.max(EDGE, Math.min(x, win.width - card.width - EDGE));
  const left = clampX((mark.left + mark.right) / 2 - card.width / 2);
  const below = mark.bottom + GAP;
  const under = win.height - EDGE - below;
  const over = mark.top - GAP - EDGE;
  if (card.height <= under) return { left, top: below };
  if (!beside || card.height <= over) return { left, top: Math.max(EDGE, mark.top - GAP - card.height) };
  if (card.height <= win.height - 2 * EDGE) {
    const top = Math.max(EDGE, Math.min((mark.top + mark.bottom) / 2 - card.height / 2, win.height - EDGE - card.height));
    if (mark.right + GAP + card.width <= win.width - EDGE) return { left: mark.right + GAP, top };
    if (mark.left - GAP - card.width >= EDGE) return { left: mark.left - GAP - card.width, top };
  }
  return under >= over ? { left, top: below, maxHeight: under } : { left, top: EDGE, maxHeight: over };
}
