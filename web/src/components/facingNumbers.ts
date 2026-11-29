// The bounds of a facing's fields, held to what the core keeps (project.rs,
// Task::validate): the cut may not end higher than the wood above the surface
// it starts on, unless that height comes from the list.

/**
 * The least "Depth below the surface" may be typed. `above` is the wood above
 * the surface as typed or as the list gives it, `height` the latter alone
 * (null until known), and `start` the depth below the surface the cut starts at.
 */
export function facingDepthMin(listed: boolean, height: number | null, start: number, above: number): number {
  // From the list the core takes any depth; what cannot be cut is said when the file is made.
  if (listed && (height === null || start > 0)) return -Infinity;
  return 0 - above;
}

/**
 * The height and depth a facing keeps when it stops taking its start from the
 * list: the depth is held to the height as it is rounded, not as it was.
 */
export function byHandFacing(height: number, depth: number): { above: number; depth: number } {
  const above = Math.round(height * 100) / 100;
  return { above, depth: Math.max(depth, 0 - above) };
}
