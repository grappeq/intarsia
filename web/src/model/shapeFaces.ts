// Which face of the material a part's shape is of, and which face is up where a step stands. A shape of the face first up has the key
// the core always gave it; a shape of another face has the face before its key, `bottom:area@1.00,2.00,3.00`, and so have the keys of
// the levels an outline keeps (`turn/shapes.rs`, `face_of`). A step holds shapes of one face, and the side it stands on says whether
// that face is up. A shape seen with the bar on the 4th axis turned to an angle (`a30:area@...`, `turn/seen_from.rs`) is of no face.
// Free of the window and of the core, so that it can be tested.

import type { Face, Feature, Step, StepSide } from "../core/types";
import { FACE_WORDS } from "./lie";
import { coreAngle } from "./slant";

/** A face of the material as a shape's key says it: the two faces a turn over brings up, and the four edges, which no turn by hand brings up yet. */
export type KeyFace = Face | "front" | "right" | "back" | "left";

/** What parts a face's mark from the key: the core's `BETWEEN`. */
const BETWEEN = ":";

/** The marks a key can start with, besides none: the core's `mark`. */
const MARKS: readonly KeyFace[] = ["bottom", "front", "right", "back", "left"];

/** What stands before the key of a shape of a direction: the core's `angle_in`. */
const DIRECTION = /^a[\d.-]+$/;

/** The faces a bar on the 4th axis has up at the quarter angles. */
const FACE_AT: Record<number, KeyFace> = { 0: "top", 90: "back", 180: "bottom", 270: "front" };

/**
 * The face of the material a key of a shape, or of a level an outline keeps, is of: the face first up where the key says none, as
 * every key written before slice 3. Null for a shape of a direction, which is of no face. The core's `face_of`.
 */
export function faceOfKey(key: string): KeyFace | null {
  const at = key.indexOf(BETWEEN);
  if (at < 0) return "top";
  const before = key.slice(0, at);
  return DIRECTION.test(before) ? null : (MARKS.find((mark) => mark === before) ?? "top");
}

/** The angle a key of a shape of a direction says (`a30:…`, `a22.5:…`), as the core keeps it; null for a key that says none. */
export function angleOfKey(key: string): number | null {
  const at = key.indexOf(BETWEEN);
  if (at < 0) return null;
  const before = key.slice(0, at);
  if (!DIRECTION.test(before)) return null;
  const angle = Number(before.slice(1));
  return Number.isFinite(angle) ? coreAngle(angle) : null;
}

/**
 * Whether a shape is one of those of the angle the bar is at. At a slant: a part's shape seen at that very angle. At 0, 90, 180 and
 * 270 a face is up and its shapes are the ones, drawn shapes being of the face first up; the core refuses `a90:` and the like there.
 */
export function shapeAtAngle(feature: Pick<Feature, "key"> | undefined | null, angle: number): boolean {
  const at = coreAngle(angle);
  const face = FACE_AT[at];
  if (face !== undefined) return faceOfShape(feature) === face;
  return !!feature && angleOfKey(feature.key) === at;
}

/** The shapes of the angle the bar is at, of a drawing's regions or the core's found shapes. */
export const shapesAtAngle = <T extends { feature?: Pick<Feature, "key"> | null }>(shapes: readonly T[], angle: number): T[] => shapes.filter((shape) => shapeAtAngle(shape.feature, angle));

/**
 * What a view shows the shapes of: a face of the material, or at a slant of a bar on the axis the angle the bar is turned to, as
 * a key says it (`a30`).
 */
export type ShownFace = KeyFace | `a${number}`;

/** The view of a slant angle. */
export const slantShown = (angle: number): ShownFace => `a${coreAngle(angle)}`;

/** The angle of a view at a slant, null for a view of a face. */
export const shownAngle = (shown: ShownFace): number | null => (/^a\d/.test(shown) ? Number(shown.slice(1)) : null);

/** Whether a shape of a part is one of those a view shows. */
export function ofShown(feature: Pick<Feature, "key"> | undefined | null, shown: ShownFace): boolean {
  const angle = shownAngle(shown);
  return angle === null ? faceOfShape(feature) === shown : !!feature && angleOfKey(feature.key) === angle;
}

/** The face of a part's shape, by its key. */
export const faceOfShape = (feature: Pick<Feature, "key"> | undefined | null): KeyFace | null => (feature ? faceOfKey(feature.key) : "top");

/** True for a shape of the face first underneath: the part as the material turned over sees it. */
export const isUnderside = (feature: Pick<Feature, "key"> | undefined | null): boolean => faceOfShape(feature) === "bottom";

/** True for one of the four edges of the material: neither the face first up nor the one underneath. */
export const isEdgeFace = (face: KeyFace | null): face is Exclude<KeyFace, "top" | "bottom"> => face !== null && face !== "top" && face !== "bottom";

/** True for a shape of an edge's page: the part as the material stood on that edge sees it. */
export const isEdgeShape = (feature: Pick<Feature, "key"> | undefined | null): boolean => isEdgeFace(faceOfShape(feature));

/** True for a shape of any face but the one first up, or of a direction: those the drawing keeps beside a part's own, for the sides a turn brings up. */
export const isOtherFace = (feature: Pick<Feature, "key"> | undefined | null): boolean => faceOfShape(feature) !== "top";

/** The key with the face or the direction taken off it: what the shape is, wherever it is seen from. A part's through hole has this key for both. */
export const keyWithoutFace = (key: string): string => (faceOfKey(key) === "top" ? key : key.slice(key.indexOf(BETWEEN) + 1));

/**
 * The face up where a step stands, from what the core says of the sides of the list (`stepSides`): the face of the step's own side.
 * A list with no sides (no turn that counts) has the face first up. A step the sides do not know yet, as one just added, lies as the
 * nearest step above it that they know, as the headings of the list take it; with `steps` not given, as the first. A side whose face
 * is neither of the two a turn over brings up gives none (null): nothing is built there yet.
 */
export function faceUpAt(sides: readonly StepSide[], stepId: string, steps?: readonly Pick<Step, "id">[]): Face | null {
  const face = faceUpOn(sides, stepId, steps);
  return face === "top" || face === "bottom" ? face : null;
}

/**
 * The face up where a step stands, whichever of the six it is: `faceUpAt` for the two a drawing is cut on, and an edge where the
 * material stands on one. A list with no sides has the face first up. Null at a slant, where no face is up.
 */
export function faceUpOn(sides: readonly StepSide[], stepId: string, steps?: readonly Pick<Step, "id">[]): Face | null {
  const side = sideAt(sides, stepId, steps);
  return side ? side.face : "top";
}

/** The side a step stands on: its own, else that of the nearest step above it the sides know, else the first. None with no sides. */
export function sideAt(sides: readonly StepSide[], stepId: string, steps?: readonly Pick<Step, "id">[]): StepSide | undefined {
  if (sides.length === 0) return undefined;
  const by = new Map(sides.map((side) => [side.stepId, side]));
  let side = by.get(stepId);
  if (!side && steps) {
    for (let at = steps.findIndex((step) => step.id === stepId) - 1; at >= 0 && !side; at--) side = by.get(steps[at].id);
  }
  return side ?? sides[0];
}

/** The numbers of the sides of the list that have `face` up, in order, each once: side 3 after two turns over has the face side 1 has. */
export function sidesWithFace(sides: readonly StepSide[], face: KeyFace): number[] {
  return [...new Set(sides.filter((side) => side.face === face).map((side) => side.side))].sort((a, b) => a - b);
}

/** True where some side of the list brings the face first underneath up: only then are the part's shapes of that face of use. */
export const undersideComesUp = (sides: readonly StepSide[]): boolean => sides.some((side) => side.face === "bottom");

/** True where some side of the list brings `face` up. */
export const faceComesUp = (sides: readonly StepSide[], face: KeyFace): boolean => sides.some((side) => side.face === face);

/** True where some side of the list brings a face other than the first up, or a slant: only then is there another page to pick shapes on. */
export const otherFaceComesUp = (sides: readonly StepSide[]): boolean => sides.some((side) => (side.face === null ? side.angle !== undefined : side.face !== "top"));

/** A face as it is said: on the 4th axis an edge's face is a face. */
export const faceSaid = (face: KeyFace, onAxis: boolean): string => (onAxis && isEdgeFace(face) ? `the ${face} face` : FACE_WORDS[face]);
