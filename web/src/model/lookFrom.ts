// The camera of the 3D stock when it has two sides to look at: above the stock's middle plane or below it. Free of the window.

export type LookFrom = "above" | "below";

/** The height of the stock's middle plane: the stock's top is 0 and its bottom is `-thickness`. */
export function middleOf(thickness: number): number {
  return -thickness / 2;
}

/** Which side of the stock's middle the camera is on, at height `z`. On the plane itself, above. */
export function sideOfCamera(z: number, thickness: number): LookFrom {
  return z >= middleOf(thickness) ? "above" : "below";
}

/** The camera's height after it goes to the mirror of where it is: its height above the middle plane negated. */
export function mirroredHeight(z: number, thickness: number): number {
  const middle = middleOf(thickness);
  return 2 * middle - z;
}

/** The camera's position mirrored through the middle plane: across and along stay, so that left stays left. */
export function mirroredPosition(position: [number, number, number], thickness: number): [number, number, number] {
  return [position[0], position[1], mirroredHeight(position[2], thickness)];
}

/** The position to look from `side`: where the camera is when it is on that side already, else its mirror. */
export function positionFor(side: LookFrom, position: [number, number, number], thickness: number): [number, number, number] {
  return sideOfCamera(position[2], thickness) === side ? position : mirroredPosition(position, thickness);
}

/**
 * The camera and its target to look from `side`: where they are when the camera is on that side already, else both mirrored through
 * the stock's middle plane, so that Below is an exact mirror of Above, the target kept on the stock as the position is.
 */
export function viewFor(
  side: LookFrom,
  position: [number, number, number],
  target: [number, number, number],
  thickness: number,
): { position: [number, number, number]; target: [number, number, number] } {
  if (sideOfCamera(position[2], thickness) === side) return { position, target };
  return { position: mirroredPosition(position, thickness), target: mirroredPosition(target, thickness) };
}
