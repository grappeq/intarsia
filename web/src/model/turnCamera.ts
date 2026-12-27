// The camera of the 3D view while a turn step is open. Free of the window, so that it can be tested.
//
// Opening a turn fits the view to a distance that holds the stock in any lie and all through a swing, from the direction the camera
// was on. Each click while it stays open keeps the user's direction and distance and moves the target to the stock's new centre.
// Closing it gives back the camera kept from before.

import { viewDistance } from "./shown";
import { boxDistance, type ViewBox } from "./axisView";
import { ARROW_MOVES, moved, sizeLying, type Arrow, type Rot } from "./lie";
import { eased } from "./turnPicture";

export type V3 = [number, number, number];

/** A camera as the page keeps it. Either part may be missing: nothing kept. */
export interface CameraKept {
  position?: V3;
  target?: V3;
  /** The lie (`lieKey`) the camera was placed for. */
  lie?: string;
  /** Set where it was placed on a bar with what holds it hidden, the view fitted to the bar alone. */
  bar?: true;
}

/** A camera that is somewhere. */
export type CameraAt = Required<Pick<CameraKept, "position" | "target">>;

/** The camera kept from before a turn was opened (a copy, so that moving the camera while the turn is open leaves it alone). */
export const copyCamera = (cam: CameraKept | undefined): CameraKept => ({
  ...(cam?.position ? { position: [...cam.position] as V3 } : {}),
  ...(cam?.target ? { target: [...cam.target] as V3 } : {}),
  ...(cam?.lie !== undefined ? { lie: cam.lie } : {}),
  ...(cam?.bar ? { bar: cam.bar } : {}),
});

/** The unit direction from the target to the camera, or null where the two are one point or one is missing. */
export function directionOf(cam: CameraKept | undefined): V3 | null {
  if (!cam?.position || !cam.target) return null;
  const d = [0, 1, 2].map((i) => cam.position![i] - cam.target![i]);
  const len = Math.hypot(d[0], d[1], d[2]);
  return len > 1e-9 ? [d[0] / len, d[1] / len, d[2] / len] : null;
}

/** The centre of the stock, whichever way it lies: the stock is `size` along x, y and z and stands on the bed at the origin. */
export const stockCentre = (size: readonly [number, number, number]): V3 => [size[0] / 2, size[1] / 2, size[2] / 2];

/**
 * How far from the stock's centre the camera stands so that the stock is in view in any lie and all through a swing: the ball about its
 * centre that holds its whole diagonal (a quarter turn about the centre never takes a corner out of it). The same for every lie.
 */
export const turnFitDistance = (size: readonly [number, number, number], fov: number, aspect: number): number => viewDistance([size[0], size[1], size[2]], fov, aspect);

/** The camera moved with its target to `target`, its direction and distance as they were: what a click keeps of the user's zoom and orbit. */
export function shiftedCamera(cam: CameraAt, target: V3): CameraAt {
  const d = [0, 1, 2].map((i) => cam.position[i] - cam.target[i]);
  return { target: [...target], position: [target[0] + d[0], target[1] + d[1], target[2] + d[2]] };
}

/**
 * How far the stock's centre has moved at time `t` (0 to 1) of the swing of `arrow` from the lie `from`: from where it is in that lie
 * to where it is in the next, eased as the picture is. The camera moves by this much, so that the material stays at the one distance
 * from its target all through the swing and at the end the target is at the new centre. `stock` is the size as it first lay.
 */
export function swingCentreOffset(from: Rot, arrow: Arrow, t: number, stock: readonly [number, number, number]): V3 {
  const e = eased(Math.min(1, Math.max(0, t)));
  const c0 = sizeLying(from, stock).map((v) => v / 2);
  const c1 = sizeLying(moved(from, ARROW_MOVES[arrow]), stock).map((v) => v / 2);
  return [(c1[0] - c0[0]) * e, (c1[1] - c0[1]) * e, (c1[2] - c0[2]) * e];
}

/** The lie (`lieKey`) the view of a list's result was last given, with the result it was of. */
export interface LieShown {
  of: object;
  lie: string;
}

/**
 * The lie to give the view of the result `of`. With a face chosen to look from, `face` is the lie of its view: undefined while the
 * view is asked for, and null where none is kept. While it is asked for, the lie stays what it was `before`, so that the camera is not
 * fitted to the step's lie and back again; a lie of another result is never held. With no face chosen, or no view kept, it is `step`,
 * the lie of the step at the point shown.
 */
export function lieToShow(before: LieShown | null, of: object, chosen: boolean, face: string | null | undefined, step: string): LieShown {
  if (!chosen || face === null) return { of, lie: step };
  if (face !== undefined) return { of, lie: face };
  return { of, lie: before?.of === of ? before.lie : step };
}

/**
 * Keeps where the camera is, the lie it was placed for and whether it was for the bar alone, which `cameraPlan` holds against what is
 * shown.
 */
export function keepAt(kept: CameraKept | undefined, position: V3, target: V3, lie: string, barAlone = false): void {
  if (!kept) return;
  kept.position = position;
  kept.target = target;
  kept.lie = lie;
  if (barAlone) kept.bar = true;
  else delete kept.bar;
}

/** The camera that has `box` in view by its corners from `direction` (a unit), aimed at its middle: how a bar is fitted. */
export function fittedToBox(direction: V3, box: ViewBox, fov: number, aspect: number): CameraAt {
  const distance = boxDistance(direction, box.size, fov, aspect);
  return { target: [...box.centre], position: [box.centre[0] + direction[0] * distance, box.centre[1] + direction[1] * distance, box.centre[2] + direction[2] * distance] };
}

/** The camera that has a block `size` large, its middle at `centre`, all in view from `direction` (a unit). */
export function fittedCamera(direction: V3, centre: V3, size: V3, fov: number, aspect: number): CameraAt {
  const distance = viewDistance(size, fov, aspect);
  return { target: [...centre], position: [centre[0] + direction[0] * distance, centre[1] + direction[1] * distance, centre[2] + direction[2] * distance] };
}

/** What the view does with the camera as its scene is made with no turn open. */
export type CameraPlan = { kind: "default" } | ({ kind: "keep" } & CameraAt) | { kind: "refit"; direction: V3; switched?: true };

/**
 * The camera kept is put back where it was while the material lies as it did when it was placed. Where the lie shown is another (the
 * stock may stand tall where it lay flat), the view is fitted anew to what is in view, from the direction the camera was on. So it is,
 * `switched`, where "Show chucks" was switched since, as seen from another view: `barAlone` says how it stands, undefined on the bed.
 */
export function cameraPlan(kept: CameraKept | undefined, lie: string, barAlone?: boolean): CameraPlan {
  if (!kept?.position || !kept.target) return { kind: "default" };
  const switched = barAlone !== undefined && !!kept.bar !== barAlone;
  if (!switched && (kept.lie === undefined || kept.lie === lie)) return { kind: "keep", position: kept.position, target: kept.target };
  const direction = directionOf(kept);
  if (!direction) return { kind: "default" };
  return switched ? { kind: "refit", direction, switched } : { kind: "refit", direction };
}
