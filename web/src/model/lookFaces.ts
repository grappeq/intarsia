// What the stock view can be looked at from besides above. The stock holds a view for each face a step has cut from (`seenFrom`); a hole
// into an edge that does not break out of the face up is in that edge's view and not in the view from above. So "Look from" offers
// Above, and one choice for each face the list has cut from at this point that is not the face up: no fixed six, only what shows a cut.
// Free of the window and of the core.

import type { BarShape, Face, TimelineStep } from "../core/types";
import { faceShort, FACES } from "./lie";

/** One choice of "Look from" besides Above: a face, and how it is named. */
export interface LookChoice {
  face: Face;
  label: string;
}

/** The angle a face of a round bar is up at, which is all there is to name it by. */
const ROUND_ANGLES: Partial<Record<Face, string>> = { top: "0°", back: "90°", bottom: "180°", front: "270°" };

/** A face in words: of a bar on the axis (`bar`) a face is a face and never an edge. */
const faceWords = (face: Face, bar?: BarShape): string => (bar ? faceShort(face).replace(/ edge$/, " face") : faceShort(face));

/** A face as a choice names it: "Front edge", "Face first underneath"; on the axis "Front face", and of a round bar the angle. */
export function lookLabel(face: Face, bar?: BarShape): string {
  const words = (bar === "round" && ROUND_ANGLES[face]) || faceWords(face, bar);
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/**
 * The faces a step of the list, up to point `at` (1 the first step), has cut from, other than the face up there: in the order of the
 * faces as the core settles ties. A step that made no file, was suppressed or could not be done cut nothing. The top and the bottom are
 * left out where the face up is one of them: the stock's own Above and Below (the camera) show those; they are choices where an edge
 * is up. Nothing for a list with no turn that counts.
 */
export function lookChoices(steps: readonly TimelineStep[], at: number, bar?: BarShape): LookChoice[] {
  const upTo = steps.slice(0, Math.max(0, at));
  // Null at a slant: no face is up there, so that none is left out as what Above already shows.
  const last = upTo[upTo.length - 1]?.side;
  const up = last ? last.face : "top";
  const cut = new Set<Face>();
  for (const step of upTo) {
    if (step.byHand || step.suppressed || step.errors.length > 0 || step.file === null || !step.side) continue;
    if (step.side.face) cut.add(step.side.face);
  }
  const flat = up === "top" || up === "bottom";
  return FACES.filter((face) => cut.has(face) && face !== up && !(flat && (face === "top" || face === "bottom"))).map((face) => ({ face, label: lookLabel(face, bar) }));
}

/** The line that says from where the stock is seen, for the status line: "Seen from the front edge, as it stood when that edge was up." */
export function seenFromNote(face: Face, bar?: BarShape): string {
  if (bar === "round") return `Seen with the bar at ${ROUND_ANGLES[face]}, as it stood when the bar was last there.`;
  return `Seen from the ${faceWords(face, bar)}, as it stood when that face was up.`;
}
