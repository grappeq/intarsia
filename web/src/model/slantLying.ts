// A bar on the 4th axis at a slant, where the page's arithmetic of lies (`lie.ts`) has nothing: one rotation about the bar's axis. A
// point `p` of the bar as it first lay stands at `R(p - c) + c'`, `R` the rotation of the angle (`slantRotation`), `c` the middle of
// the bar as it first lay and `c'` the middle of the page of that angle: the core's `on_page` (`turn/stood.rs`). Along the bar nothing
// moves. Free of the window and of the core, so that it can be tested.

import { coreAngle, slantRotation } from "./slant";
import type { Rot } from "./lie";
import type { Size } from "./lying";
import type { Shown } from "./shown";

type P3 = [number, number, number];

/**
 * The size (long, wide, high) of the bar `first` large as it first lay once it stands at `angle`, as the core works it out
 * (`turn/slant.rs`): for an open turn that no side has yet. A round bar is as wide and as high as it is across at any angle.
 */
export function sizeAtAngle(angle: number, first: Size, round: boolean): P3 {
  const [long, deep, thick] = first;
  if (round) return [long, thick, thick];
  const a = (coreAngle(angle) * Math.PI) / 180;
  const [s, c] = [Math.abs(Math.sin(a)), Math.abs(Math.cos(a))];
  return [long, deep * c + thick * s, deep * s + thick * c];
}

/** The text of the angle's rotation, nine numbers row by row, as `lieShownKey` gives it of a side at a slant: what views tell one lie from another by. */
export const angleKey = (angle: number): string => slantRotation(angle).flat().join(",");

/** A direction of the bar as it first lay, where it points once the bar is at `angle`. */
export function directionAtAngle(angle: number, [x, y, z]: readonly [number, number, number]): P3 {
  const [, [, c, ms], [, s]] = slantRotation(angle);
  return [x, c * y + ms * z, s * y + c * z];
}

/** How a view has the bar turned from how it first lay, what a face's direction in it is undone by (`firstDirection`): the whole rotation at a slant, else the lie. */
export const viewTurnedBy = (angle: number | undefined, lie: Rot | null): Rot | null => (angle === undefined ? lie : slantRotation(angle));

/** `directionAtAngle` undone. */
export const directionFromAngle = (angle: number, direction: readonly [number, number, number]): P3 => directionAtAngle(-angle, direction);

/** A point of the bar as it first lay (`first` large), where it stands once the bar is at `angle` and `seen` large there. */
export function pointAtAngle(angle: number, first: Size, seen: Size, [x, y, z]: readonly [number, number, number]): P3 {
  const [, ay, az] = directionAtAngle(angle, [0, y - first[1] / 2, z - first[2] / 2]);
  return [x, ay + seen[1] / 2, az + seen[2] / 2];
}

/** `pointAtAngle` undone: a point of the page of `angle`, where it was as the bar first lay. */
export const pointFromAngle = (angle: number, first: Size, seen: Size, point: readonly [number, number, number]): P3 => pointAtAngle(-angle, seen, first, point);

function carried(parts: readonly Shown[], point: (p: P3) => P3): Shown[] {
  return parts.map((part) => {
    const out = new Float32Array(part.triangles.length);
    for (let i = 0; i + 2 < out.length; i += 3) out.set(point([part.triangles[i] + part.at[0], part.triangles[i + 1] + part.at[1], part.triangles[i + 2] + part.at[2]]), i);
    return { id: part.id, triangles: out, at: [0, 0, 0] };
  });
}

/**
 * The parts as they stand with the bar at `angle`: each one's triangles with the part's place worked in, as `shownLying` does it for a
 * lie. The winding of a triangle is kept, for a rotation is no mirror.
 */
export const partsAtAngle = (parts: readonly Shown[], angle: number, first: Size, seen: Size): Shown[] => carried(parts, (p) => pointAtAngle(angle, first, seen, p));

/** `partsAtAngle` undone. */
export const partsFromAngle = (parts: readonly Shown[], angle: number, first: Size, seen: Size): Shown[] => carried(parts, (p) => pointFromAngle(angle, first, seen, p));
