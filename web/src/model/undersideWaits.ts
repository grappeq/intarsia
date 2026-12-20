// A step tied to a part's shapes of a face that is not up where the step stands waits: it keeps its shapes, is marked, and gives no
// file until it is dragged back, or given shapes of the face that is up. Said in a short line for the step's row and in a sentence
// for its detail and Export; the core's own refusal (`turn::refusals`) stays what a build says. Free of the window and of the core.

import type { Design, Project, Step, StepSide } from "../core/types";
import { sidesCache } from "../state/sidesCache";
import { sidesKey, sideOf } from "../state/turn";
import { turnCounts } from "./undersides";
import { faceOfShape, faceUpAt, sidesWithFace, type KeyFace } from "./shapeFaces";

/** What a waiting step says of itself. */
export interface Waiting {
  /** The faces its shapes are of that are not up where it stands. */
  faces: KeyFace[];
  /** The numbers of the sides that have those faces up, in order. None where no side shows them now, as after the turn is deleted. */
  sides: number[];
  /** For the step's line: "Shapes are on side 2". */
  line: string;
  /** For its detail and Export: what is the matter and what to do. */
  detail: string;
}

/** "side 2", "sides 2 and 4", "sides 2, 4 and 6". */
export function sidesWords(sides: readonly number[]): string {
  if (sides.length === 1) return `side ${sides[0]}`;
  return `sides ${sides.slice(0, -1).join(", ")} and ${sides[sides.length - 1]}`;
}

/**
 * Whether a step waits, and for what: it holds shapes of a part of a face that is not up where it stands (`faceUpAt`), one of the
 * step's side after a turn, or a step before the turn that holds shapes of the underside. Null for a step that holds none, or none of
 * the wrong face, and for every step of a list with no turn that holds only shapes of the face first up, as every project written
 * before slice 3.
 */
export function stepWaiting(step: Pick<Step, "id" | "regionIds">, design: Pick<Design, "regions"> | null | undefined, sides: readonly StepSide[], steps?: readonly Pick<Step, "id">[]): Waiting | null {
  if (!design || step.regionIds.length === 0) return null;
  const up = faceUpAt(sides, step.id, steps);
  const faces: KeyFace[] = [];
  for (const region of design.regions) {
    if (!region.feature || !step.regionIds.includes(region.id)) continue;
    const face = faceOfShape(region.feature);
    if (face !== up && !faces.includes(face)) faces.push(face);
  }
  if (faces.length === 0) return null;
  // With no sides, every step is on side 1, which has the face first up.
  const where = [...new Set(faces.flatMap((face) => (sides.length === 0 ? (face === "top" ? [1] : []) : sidesWithFace(sides, face))))].sort((a, b) => a - b);
  const here = sideOf([...sides], step.id);
  if (where.length === 0) {
    return {
      faces,
      sides: where,
      line: "Shapes are on no side now",
      detail: `Its shapes are of the part's other face, which no side shows now. No file until a turn is back or you pick shapes of side ${here}.`,
    };
  }
  return {
    faces,
    sides: where,
    line: `Shapes are on ${sidesWords(where)}`,
    detail: `Its shapes are on ${sidesWords(where)}. No file until you drag it back or pick shapes of side ${here}.`,
  };
}

/** The sides of a project's steps as the page last had them from the core, for where no hook can be called: none for a list with no turn, or one not asked about yet. */
export const sidesOf = (project: Pick<Project, "id" | "steps">): StepSide[] => sidesCache.peek(project.id, sidesKey(project.steps));

/**
 * `stepWaiting` for a step of a project, by the sides the page has. Null while a list with a turn that counts has no sides yet
 * (the core has not answered), which is not a list with no turn: nothing is said of a step until they are known.
 */
export function waitingOf(project: Pick<Project, "id" | "steps" | "design">, step: Pick<Step, "id" | "regionIds">): Waiting | null {
  const sides = sidesOf(project);
  if (sides.length === 0 && turnCounts(project.steps)) return null;
  return stepWaiting(step, project.design, sides, project.steps);
}
