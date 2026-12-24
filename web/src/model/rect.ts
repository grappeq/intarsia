// Boxes of a view, for the handles that keep within it and clear of what floats over it. Free of the window.

/** A box of the view: left, top, right, bottom. */
export type Rect = readonly [number, number, number, number];

/** Whether two boxes lie over one another. */
export const overlaps = (a: Rect, b: Rect): boolean => a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
