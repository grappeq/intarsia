// The faces of a part, as the reader gives them: telling a list that is one
// from one that is not, and cutting it to one body of a file with several.
// Free of the window, the reader and the core, so that it can be tested.

import type { GivenPart } from "../core/protocol";
import { rangeOf } from "./bodies";
import type { FaceKind, PartFace } from "./reader";

/** What is said of a part whose faces are left out, as not fitting its triangles: in the core's own words for it. */
export const FACES_SET_ASIDE = "The part's faces do not fit its triangles, so its holes are told from its triangles alone.";

const KINDS: readonly FaceKind[] = ["plane", "cylinder", "cone", "torus", "sphere", "other"];

const whole = (n: unknown): n is number => Number.isInteger(n) && (n as number) >= 0;
const finite = (n: unknown): n is number => typeof n === "number" && Number.isFinite(n);
const point = (p: unknown): boolean => Array.isArray(p) && p.length === 3 && p.every(finite);

/**
 * True for what a part's faces are, as docs/formats.md writes them and as the core takes them (`fit` in holes.rs), for a part of
 * `triangles` triangles whose bodies begin at `starts`:
 *
 * - faces of a known kind, in the order of the triangles, each with one triangle or more, each run beginning where the one before
 *   ended, the first at 0 and the last ending at the last triangle;
 * - bodies beginning each later than the one before, the first at 0, each where a face begins, so that no face is of two;
 * - the faces each meets by their place in the list, smallest first, each once, never itself, each naming it back;
 * - the surface's numbers, where a face has them, numbers, and its area a number of 0 or more.
 */
export function areFaces(faces: unknown, triangles: number, starts?: readonly number[]): faces is PartFace[] {
  if (!Array.isArray(faces)) return false;
  let next = 0;
  const begins = new Set<number>();
  for (let i = 0; i < faces.length; i++) {
    const face = faces[i] as Partial<PartFace>;
    if (!face || typeof face !== "object" || !KINDS.includes(face.kind as FaceKind)) return false;
    if (!whole(face.first) || !whole(face.count) || face.count < 1 || face.first !== next) return false;
    begins.add(face.first);
    next = face.first + face.count;
    if (typeof face.reversed !== "boolean" || !finite(face.area) || face.area < 0) return false;
    const meets = face.meets;
    if (!Array.isArray(meets) || !meets.every((j, at) => whole(j) && j < faces.length && j !== i && (at === 0 || j > meets[at - 1]))) return false;
    for (const key of ["normal", "axis", "at"] as const) if (face[key] !== undefined && !point(face[key])) return false;
    for (const key of ["radius", "semiAngle", "minor", "sweep"] as const) if (face[key] !== undefined && !finite(face[key])) return false;
  }
  if (next !== triangles) return false;
  // Each face a face meets names it back.
  const all = faces as PartFace[];
  if (!all.every((face, i) => face.meets.every((j) => all[j].meets.includes(i)))) return false;
  // A body's triangles are a face's from its first on: no face is of two bodies.
  const bodies = starts ?? [];
  return bodies.every((start, i) => whole(start) && (i === 0 ? start === 0 : start > bodies[i - 1]) && start < triangles && begins.has(start));
}

/**
 * The faces of the triangles `range` names, from which up to which, the last not among them, as for one body of a file with
 * several: `first` counted from the range's first triangle, `meets` among those faces alone. All of them for no range. Undefined
 * for a part read without faces, and for faces that do not begin and end where the range does, which are then not used.
 */
export function facesInRange(faces: readonly PartFace[] | undefined, range: readonly [number, number] | null): PartFace[] | undefined {
  if (!faces) return undefined;
  if (!range) return faces as PartFace[];
  const [from, to] = range;
  const begin = faces.findIndex((face) => face.first >= from);
  const end = faces.findIndex((face) => face.first >= to);
  const mine = faces.slice(begin < 0 ? faces.length : begin, end < 0 ? faces.length : end);
  const first = mine[0]?.first ?? from;
  const last = mine.length > 0 ? mine[mine.length - 1].first + mine[mine.length - 1].count : from;
  if (first !== from || last !== to) return undefined;
  return mine.map((face) => ({
    ...face,
    first: face.first - from,
    meets: face.meets.map((j) => j - begin).filter((j) => j >= 0 && j < mine.length),
  }));
}

/** What the core is handed of a part for a question, and whether the part's faces were left out of it as not fitting its triangles. */
export interface Handed {
  part: GivenPart;
  setAside: boolean;
}

/**
 * What the core is handed of a part for a question about the triangles `range` names, one body of a file with several: those
 * triangles, and their faces with `first` counted from the body's first triangle and `meets` from its first face, as the core
 * takes them. All of the part for no range. Faces that do not fit those triangles are left out, and the triangles are handed all
 * the same: a part is always used without its faces where they do not fit.
 */
export function partInRange(part: GivenPart, range: readonly [number, number] | null): Handed {
  const triangles = rangeOf(part.triangles, range);
  const cut = facesInRange(part.faces, range);
  const faces = cut && areFaces(cut, triangles.length / 9) ? cut : undefined;
  return { part: { triangles, ...(faces ? { faces } : {}) }, setAside: part.faces !== undefined && faces === undefined };
}
