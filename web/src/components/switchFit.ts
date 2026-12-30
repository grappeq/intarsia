// How many of a row's switches fit it, and where the menu of the rest stands. Free of the window.

/**
 * How many of the switches are shown, from the first: all of them where they fit `available`, else as many as fit beside the button
 * "More". `widths`: each switch's, `more`: the button's, `gap`: between two. A width not yet known (0) keeps them all.
 */
export function howManyFit(widths: readonly number[], more: number, gap: number, available: number): number {
  const all = widths.length;
  if (!(available > 0)) return all;
  // Half a pixel is none: widths are measured in fractions.
  const room = available + 0.5;
  if (widths.reduce((sum, w) => sum + w, 0) + gap * Math.max(0, all - 1) <= room) return all;
  let used = more;
  let fit = 0;
  while (fit < all - 1 && used + widths[fit] + gap <= room) used += widths[fit++] + gap;
  return fit;
}

/** Where the menu begins along the row: its right end under the button's (`buttonRight`), but never past either end of the row. */
export function menuLeft(buttonRight: number, menu: number, row: number): number {
  return Math.max(0, Math.min(buttonRight - menu, row - menu));
}
