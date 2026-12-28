// Which faces of a part are alike a picked one: the same kind of surface, the same size and as far from the bar's axis, within
// 0.01 mm. The size is that of the surface (the side of a square of its area) and its radii. Free of the window.

import type { PickedFace } from "../core/types";
import { faceOfPick, type BarFace } from "./latheFaces";

/** How far two lengths of alike faces may differ, mm, and two half angles of cones, radians. */
const SAME = 0.01;
const SAME_ANGLE = 0.001;

const near = (a: number | undefined, b: number | undefined, by: number) => Math.abs((a ?? 0) - (b ?? 0)) <= by;

export const alike = (a: BarFace, b: BarFace): boolean =>
  a.kind === b.kind &&
  a.reversed === b.reversed &&
  near(Math.sqrt(a.surface), Math.sqrt(b.surface), SAME) &&
  near(a.radius, b.radius, SAME) &&
  near(a.minor, b.minor, SAME) &&
  near(a.semiAngle, b.semiAngle, SAME_ANGLE) &&
  near(a.off, b.off, SAME);

/** The face adding those alike goes by: the one picked last that is a face of the part now, by its place in `faces`; -1 where none is. */
export function lastPicked(faces: readonly BarFace[], picked: readonly PickedFace[]): number {
  for (let i = picked.length - 1; i >= 0; i--) {
    const at = faceOfPick(faces, picked[i]);
    if (at >= 0) return at;
  }
  return -1;
}

/** The faces alike the face at `of` that can be picked, itself among them, by their places in `faces`. */
export function alikeFaces(faces: readonly BarFace[], of: number): number[] {
  const one = faces[of];
  return one ? faces.flatMap((face, i) => (!face.along && alike(one, face) ? [i] : [])) : [];
}

/** `picked` with all the faces alike the one picked last added after it. The same list where there are none to add. */
export function withAllAlike(faces: readonly BarFace[], picked: readonly PickedFace[]): PickedFace[] {
  const have = new Set(picked.map((one) => one.first));
  const more = alikeFaces(faces, lastPicked(faces, picked)).map((i) => faces[i].pick).filter((face) => !have.has(face.first));
  return more.length === 0 ? (picked as PickedFace[]) : [...picked, ...more];
}

/** How many faces `withAllAlike` would add to `picked`. */
export const alikeToAddCount = (faces: readonly BarFace[], picked: readonly PickedFace[]): number => withAllAlike(faces, picked).length - picked.length;

/** What the button that adds them says, and says pointed at and to a screen reader, as a pocket's shapes have it (`alikeWords`). */
export const alikeFacesWords = (count: number): { label: string; title: string } => ({
  label: `+ ${count} alike`,
  title: count === 1 ? "Add the 1 other face like the one picked last" : `Add the ${count} other faces like the one picked last`,
});
