// The swing of a turn's panel, shared with the 3D view so that the material there turns as the picture does. The panel sets it
// each frame of a swing and clears it at the end; the view reads it. Free of the window: a plain store with subscribers, and the
// arithmetic of the pose the view gives its scene.

import { lieKey } from "../model/lying";
import { ARROW_MOVES, moved, sizeLying, type Arrow, type Rot } from "../model/lie";
import { eased, rotationAbout, type Mat } from "../model/turnPicture";

/** A swing in progress: the lie it turns from, the arrow, and how far through it is in time (0 to 1). */
export interface LiveSwing {
  from: Rot;
  arrow: Arrow;
  t: number;
}

let current: LiveSwing | null = null;
const listeners = new Set<() => void>();

/** The swing now, or null. */
export const liveSwing = (): LiveSwing | null => current;

/** Sets the swing (or clears it with null) and tells whoever is listening. */
export function setLiveSwing(next: LiveSwing | null): void {
  current = next;
  for (const listener of [...listeners]) listener();
}

/** Calls `listener` at each change of the swing; returns the way to stop. */
export function subscribeSwing(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** How the scene's content is put while it swings: the point `p` of the scene goes to `matrix * p + offset`. */
export interface SwingPose {
  matrix: Mat;
  offset: [number, number, number];
}

export const NO_SWING_POSE: SwingPose = { matrix: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], offset: [0, 0, 0] };

/**
 * The pose of a scene made for the lie `swing.from` at `swing.t`: turned about the stock's centre by the move's quarter, eased as the
 * picture is, with that centre carried from its height in the old lie to its height in the new one, so that the material lands on the
 * bed. `stock` is the size as it first lay. At t = 0 it is the identity; at t = 1 it is what makes the old scene the new one.
 */
export function liveSwingPose(swing: LiveSwing, stock: readonly [number, number, number]): SwingPose {
  const move = ARROW_MOVES[swing.arrow];
  const t = Math.min(1, Math.max(0, swing.t));
  const e = eased(t);
  const angle = (move.angle === 270 ? -90 : move.angle) * e;
  const matrix = rotationAbout(move.about, angle);
  const next = moved(swing.from, move);
  const c0 = sizeLying(swing.from, stock).map((v) => v / 2);
  const c1 = sizeLying(next, stock).map((v) => v / 2);
  const c = c0.map((v, i) => v + (c1[i] - v) * e);
  const rc = [0, 1, 2].map((i) => matrix[i][0] * c0[0] + matrix[i][1] * c0[1] + matrix[i][2] * c0[2]);
  return { matrix, offset: [c[0] - rc[0], c[1] - rc[1], c[2] - rc[2]] };
}

/**
 * The pose a scene made for the lie `sceneLie` is left in when the swing `last` ends: the end of that swing, which looks as the scene for
 * the next lie does, so that there is no frame of the old lie unturned while React makes the new scene. Null where the swing was of
 * another lie: the scene is not the one that swung.
 */
export function poseWhenSwingEnds(last: LiveSwing | null, sceneLie: string, stock: readonly [number, number, number]): SwingPose | null {
  return last && lieKey(last.from) === sceneLie ? liveSwingPose({ ...last, t: 1 }, stock) : null;
}

/**
 * Whether the scene's pose is put back to none, once React has committed: where no swing is live and no turn is open. With a turn open
 * the pose waits for the scene of the new lie, which starts with none; a turn that is closed leaves no rotation behind.
 */
export const poseIsReset = (swingLive: boolean, turnOpen: boolean): boolean => !swingLive && !turnOpen;
