// Keeping what opens over the page inside the window.

/**
 * How far to move something that opens at `left`, `width` wide, sideways so it lies
 * inside a window `windowWidth` wide, at least `edge` from either side. Something
 * wider than the room starts at the left edge.
 */
export function shiftIntoWindow(left: number, width: number, windowWidth: number, edge = 4): number {
  const fits = Math.max(edge, Math.min(left, windowWidth - edge - width));
  return fits - left;
}
