// The points of a selection's box that the toolbar's X and Y are read at.

/**
 * The points of the selection's box that X and Y can be read at, and that
 * stay put while it is resized: counted from its left and bottom, as they lie
 * in a 3 by 3 grid read from the top left.
 */
export const ANCHORS: { label: string; at: [number, number] }[] = [
  { label: "the top-left corner", at: [0, 1] },
  { label: "the middle of the top edge", at: [0.5, 1] },
  { label: "the top-right corner", at: [1, 1] },
  { label: "the middle of the left edge", at: [0, 0.5] },
  { label: "the middle", at: [0.5, 0.5] },
  { label: "the middle of the right edge", at: [1, 0.5] },
  { label: "the bottom-left corner", at: [0, 0] },
  { label: "the middle of the bottom edge", at: [0.5, 0] },
  { label: "the bottom-right corner", at: [1, 0] },
];
