// A step tied to a part's shapes of a face that is not up where the step stands waits: it keeps its shapes, is marked, and gives no
// file until it is dragged back, or given shapes of the face that is up. Said in a short line for the step's row and in a sentence
// for its detail and Export; the core's own refusal (`turn::refusals`) stays what a build says. A step on drawn shapes with an edge up
// is refused alike, in the core's words (`drawn_on_edge`), and gives no file. Free of the window and of the core.

import type { Design, Project, Step, StepSide } from "../core/types";
import { sidesCache } from "../state/sidesCache";
import { sidesAskedKey } from "../state/sidesAsked";
import { sideOf } from "../state/turn";
import { isByHand } from "../state/model";
import { turnCounts } from "./undersides";
import { facesBroughtUp } from "./facesUp";
import { sidesNow } from "./sidesNow";
import { FACE_WORDS } from "./lie";
import { angleOfKey, faceOfShape, faceUpOn, isEdgeFace, sideAt, sidesWithFace, type KeyFace } from "./shapeFaces";
import { angleWhy } from "./angleShapes";
import { coreAngle } from "./slant";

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

/** What the core says of a step on drawn shapes with an edge up (`drawn_on_edge`, `turn/page.rs`): an edge has no page to draw on yet. */
export const drawnOnEdgeWords = (edge: KeyFace): string =>
  `An edge has no page to draw on yet: drawn shapes are not cut with ${FACE_WORDS[edge]} up. Choose the part's shapes seen from ${FACE_WORDS[edge]}, which can be cut, or move the step.`;

/** The same of a bar on the 4th axis, which has no edge: the core says it by the bar's angle (`drawn_on_edge`). */
export const drawnOnAxisWords = (angle: number): string =>
  `Drawn shapes are not cut with the bar turned to ${angle}° yet: they are cut with it at 0° or at 180°. Choose the part's shapes of this side, which can be cut, or move the step.`;

/** A face as it is said: on the 4th axis an edge's face is a face. */
const faceSaid = (face: KeyFace, onAxis: boolean): string => (onAxis && isEdgeFace(face) ? `the ${face} face` : FACE_WORDS[face]);

/** "the front edge", "the front edge and the back edge", "the front edge, the face first underneath and the left edge". */
const facesWords = (faces: readonly KeyFace[], onAxis: boolean): string => (faces.length === 1 ? faceSaid(faces[0], onAxis) : `${faces.slice(0, -1).map((face) => faceSaid(face, onAxis)).join(", ")} and ${faceSaid(faces[faces.length - 1], onAxis)}`);

/**
 * Whether a step waits, and for what: it holds shapes of a part of a face that is not up where it stands (`faceUpAt`), one of the
 * step's side after a turn, or a step before the turn that holds shapes of the underside. Null for a step that holds none, or none of
 * the wrong face, and for every step of a list with no turn that holds only shapes of the face first up, as every project written
 * before slice 3.
 */
export function stepWaiting(
  step: Pick<Step, "id" | "regionIds"> & Partial<Pick<Step, "task">>,
  design: Pick<Design, "regions"> | null | undefined,
  sides: readonly StepSide[],
  steps?: readonly Pick<Step, "id">[],
  /** Why a part has no shapes of an angle, where finding them failed (`angleWhy`). */
  why?: (modelId: number, angle: number) => string | null,
): Waiting | null {
  if (!design || step.regionIds.length === 0) return null;
  const up = faceUpOn(sides, step.id, steps);
  const faces: KeyFace[] = [];
  let drawn = false;
  let directed = false;
  // Of the shapes of a direction: their angles, whether any is lost, and their parts.
  const angles: number[] = [];
  const parts: number[] = [];
  let lost = false;
  for (const region of design.regions) {
    if (!step.regionIds.includes(region.id)) continue;
    if (!region.feature) {
      drawn = true;
      continue;
    }
    const face = faceOfShape(region.feature);
    // A shape of a direction is of no face: the core builds on it or refuses, in its own words in the step's errors.
    if (face === null) {
      directed = true;
      const angle = angleOfKey(region.feature.key);
      if (angle !== null && !angles.includes(angle)) angles.push(angle);
      lost ||= region.feature.lost === true;
      if (!parts.includes(region.feature.model)) parts.push(region.feature.model);
      continue;
    }
    if (!parts.includes(region.feature.model)) parts.push(region.feature.model);
    if (face !== up && !faces.includes(face)) faces.push(face);
  }
  const turned = sideAt(sides, step.id, steps)?.angle;
  const onAxis = sides.some((side) => side.angle !== undefined);
  // At a slant, shapes of another angle, in the core's words (`turn/direction.rs`); at a quarter the core says it on the step.
  const other = turned === undefined ? undefined : angles.find((angle) => angle !== coreAngle(turned));
  if (up === null && other !== undefined && step.task?.type !== "turn" && !drawn) {
    const at = coreAngle(turned!);
    return { faces, sides: [], line: `Shapes are seen at ${other}°`, detail: `Its shapes are the part's seen with the bar turned to ${other}°, and here the bar is turned to ${at}°: choose the part's shapes seen with the bar turned to ${at}°, or move the step.` };
  }
  // A face is up here and the step holds shapes of a turned bar, as after the slant turn is deleted or suppressed: the core refuses
  // them (`turn/direction.rs`, `refusal`). Only for a step that cuts, which a step with no task is not known to be.
  if (up !== null && angles.length > 0 && step.task && !isByHand(step.task)) {
    const seen = angles[0];
    const detail =
      turned !== undefined && coreAngle(turned) === seen
        ? `Its shapes are the part's seen with the bar turned to ${seen}°: no step cuts such shapes here. Choose the part's shapes seen from the face that is up.`
        : `Its shapes are the part's seen with the bar turned to ${seen}°, and it is not turned so here: choose the part's shapes of the side that is up, or put a turn to ${seen}° before this step.`;
    return { faces, sides: [], line: `Shapes are seen at ${seen}°`, detail };
  }
  // At a slant no face is up: said in the core's words (`turn/unbuilt.rs`, `at_a_slant`, and `turn/at_slant.rs`, `refusal`).
  if (up === null) {
    // A turn cuts nothing, whatever shapes it carries.
    if (step.task?.type === "turn") return null;
    const failed = turned === undefined ? null : (parts.map((part) => why?.(part, turned)).find(Boolean) ?? null);
    if (!drawn && (directed || faces.length === 0)) {
      // Shapes of this angle: why they are not to be had, or that they are lost. Else the core says what is refused.
      if (failed && directed) return { faces, sides: [], line: "Shapes not found", detail: failed };
      return lost ? { faces, sides: [], line: "Shapes are lost", detail: "Its shapes were found before the bar was changed, the part moved or turned, or its file replaced. Write the part's shapes anew, or take them out of the step." } : null;
    }
    const angle = `${turned}°`;
    return drawn
      ? { faces, sides: [], line: "Drawn shapes cannot be cut here", detail: `Drawn shapes are not cut with the bar turned to ${angle} yet: they are cut with it at 0° or at 180°. Move the step to such a side.` }
      : {
          faces,
          sides: [],
          line: "Shapes are not cut at this angle",
          detail: `Its shapes are the part's seen from ${faceSaid(faces[0], true)}, and here the bar is turned to ${angle}: choose the part's shapes seen with the bar turned to ${angle}, or move the step.${failed ? ` ${failed}` : ""}`,
        };
  }
  if (faces.length === 0) {
    // Drawn shapes have no page on an edge: refused, as a step that waits is, with no file.
    return drawn && isEdgeFace(up) ? { faces: [], sides: [], line: "Drawn shapes cannot be cut here", detail: turned === undefined ? drawnOnEdgeWords(up) : drawnOnAxisWords(coreAngle(turned)) } : null;
  }
  // With no sides, every step is on side 1, which has the face first up.
  const where = [...new Set(faces.flatMap((face) => (sides.length === 0 ? (face === "top" ? [1] : []) : sidesWithFace(sides, face))))].sort((a, b) => a - b);
  const here = sideOf([...sides], step.id);
  if (where.length === 0) {
    if (faces.some((face) => face !== "bottom")) {
      return {
        faces,
        sides: where,
        line: `Shapes are on ${facesWords(faces, onAxis)}`,
        detail: `Its shapes are on ${facesWords(faces, onAxis)}, and no turn brings ${faces.length === 1 ? "it" : "them"} up. No file until a turn stands before it or you pick shapes of side ${here}.`,
      };
    }
    return {
      faces,
      sides: where,
      line: "Shapes are underneath",
      detail: `Its shapes are underneath, and no turn brings them up. No file until a turn over stands before it or you pick shapes of side ${here}.`,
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
export const sidesOf = (project: Pick<Project, "id" | "steps" | "design" | "base">): StepSide[] => sidesCache.peek(project.id, sidesAskedKey(project));

/**
 * `stepWaiting` for a step of a project, by the sides the page has. Null while a list with a turn that counts has no sides yet
 * (the core has not answered), which is not a list with no turn: nothing is said of a step until they are known.
 */
export function waitingOf(project: Pick<Project, "id" | "steps" | "design" | "base">, step: Pick<Step, "id" | "regionIds">): Waiting | null {
  const sides = sidesOf(project);
  if (sides.length === 0 && turnCounts(project.steps)) return null;
  return stepWaiting(step, project.design, sidesNow(sides, project.steps), project.steps, (part, angle) => angleWhy(project, part, angle));
}

/** What a step says while the list's sides are not known yet and it holds shapes that are not of the face first up: which side it is cut from is not known. */
export const SIDES_NOT_KNOWN = "Which side it is cut from is not known yet: the list's turns are being worked out. No file until they are.";

/**
 * Whether a step's files are held back because the list's sides are not known yet: a turn counts, the core has not said the sides,
 * and the step holds a shape of the face underneath, which waits or not by the side it stands on. A step that waits (`waitingOf`) says
 * so first; one that holds only shapes of the face first up, or none, is not held. For where files are asked of the core: the marks
 * of the page say nothing in that moment.
 */
export function heldFor(project: Pick<Project, "id" | "steps" | "design" | "base">, step: Pick<Step, "id" | "regionIds">): Waiting | null {
  const waiting = waitingOf(project, step);
  if (waiting || sidesOf(project).length > 0 || !turnCounts(project.steps) || !project.design) return waiting;
  // A shape of a direction is not held back: whether it is cut is the core's to say.
  const other = project.design.regions.find((region) => region.feature && step.regionIds.includes(region.id) && faceOfShape(region.feature) !== null && faceOfShape(region.feature) !== "top");
  // Drawn shapes are held back too where the list stands the material on an edge: whether one is up where the step stands is not known.
  const drawn = facesBroughtUp(project.steps).some(isEdgeFace) && project.design.regions.some((region) => !region.feature && step.regionIds.includes(region.id));
  return other || drawn ? { faces: other ? [faceOfShape(other.feature)!] : [], sides: [], line: "Sides not known yet", detail: SIDES_NOT_KNOWN } : null;
}
