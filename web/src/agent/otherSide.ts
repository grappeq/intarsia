// What an agent is told of a part's other side, once a turn over brings the face first underneath up: which face each shape of a part
// is of, what waits, what the other side brings up, what no side reaches, and where a new step on the underside's shapes goes and what
// it can take. The page's own controls do the same through `newStepPlace` and `partShapesTaken`. Free of the window; the core is
// reached only for what no side reaches, through the page's notes of it. A list with no turn that counts says none of it.

import type { Design, DesignRegion, Feature, PlacedModel, Project, Step, StepSide, StepType, Unreached } from "../core/types";
import { isPlainEdge, shapesOfFace, undersideOf } from "../model/features";
import { unreachedNotes } from "../model/live";
import { newStepPlace } from "../model/newStepPlace";
import { fromOtherSides } from "../model/otherSides";
import { partShapesTaken } from "../model/partShapeKinds";
import { angleOfKey, faceOfShape, isEdgeFace, isEdgeShape, sidesWithFace } from "../model/shapeFaces";
import { heldFor, stepWaiting, type Waiting } from "../model/undersideWaits";
import { coreAngle, hasSlantTurn } from "../model/slant";
import { SLANTS_NOT_COUNTED, unreachedRows } from "../model/unreachedRows";
import { hasTurnCounted, sidesFor } from "./turn";

const r3 = (n: number) => Math.round(n * 1000) / 1000;

/** For a part's shape: the face it is of and the sides that have that face up, once a turn counts in the list; nothing before. */
export function faceSaid(feature: Pick<Feature, "key"> | undefined | null, sides: readonly StepSide[]): { face?: string; sides?: number[] } {
  if (!feature || !hasTurnCounted([...sides])) return {};
  const face = faceOfShape(feature);
  if (face === null) return {};
  return { face, sides: sidesWithFace(sides, face) };
}

/**
 * Whether a step waits, by the sides the core said when it was asked (`said`), or the page's own where they were not asked for in this
 * answer: the same words the page shows (`waitingOf`).
 */
export function waitingFor(project: Pick<Project, "id" | "steps" | "design" | "base">, step: Pick<Step, "id" | "regionIds">, sides: readonly StepSide[]): Waiting | null {
  return sides.length > 0 ? stepWaiting(step, project.design, sides, project.steps) : heldFor(project, step);
}

/** A waiting step's answer: why, as the page says it, and the sides its shapes are on. */
export const waitsSaid = (waiting: Waiting | null): { waiting?: { shapesOnSides: number[]; says: string } } => (waiting ? { waiting: { shapesOnSides: waiting.sides, says: waiting.detail } } : {});

/** What a list's step errors are where a step waits: why it waits, in the page's words, in place of the core's refusal. */
export const errorsOf = (errors: string[], waiting: Waiting | null): string[] => (waiting ? [waiting.detail] : errors);

/** For a part: how many shapes it has of the face first underneath (not lost, plain edges apart), and what the other side brings up. */
export function partOtherSide(design: Design, model: Pick<PlacedModel, "id">, sides: readonly StepSide[]) {
  if (!hasTurnCounted([...sides])) return {};
  const under = undersideOf(design, model.id).filter((r) => !isPlainEdge(r.feature) && !r.feature?.lost).length;
  const from = fromOtherSides(design, model.id, sides);
  // A part's shapes of each edge, kept on that edge's own page: counted apart, as the underside's are.
  const edges = Object.fromEntries(
    (["front", "back", "left", "right"] as const).map((face) => [face, shapesOfFace(design, model.id, face).filter((r) => !isPlainEdge(r.feature) && !r.feature?.lost).length]).filter(([, n]) => (n as number) > 0),
  );
  return {
    ...(under > 0 ? { undersideShapes: under } : {}),
    ...(Object.keys(edges).length > 0 ? { edgeShapes: edges } : {}),
    ...(from ? { fromOtherSide: { sides: from.sides, says: from.text, counts: Object.fromEntries(Object.entries(from.counts).filter(([, n]) => n > 0)) } } : {}),
  };
}

/** What no side reaches of a part, as an agent is told it: the faces, with where, how high and how large, and their total. */
export function unreachedAs(unreached: Unreached, slants = false) {
  const rows = unreachedRows(unreached);
  return {
    count: unreached.faces.length,
    area: r3(unreached.area),
    says: "No side of the list reaches these faces of the part, from any face that comes up: read from the part's own geometry, not from what the steps cut. What a lathe profile turns counts as reached once the stock is worked out with it. The files are still given." + (slants ? ` ${SLANTS_NOT_COUNTED}` : ""),
    faces: rows.map((row, i) => ({
      label: row.label,
      ...(row.face !== undefined ? { faceOfFile: row.face } : {}),
      at: { x: r3(row.at[0]), y: r3(row.at[1]) },
      lowMm: r3(unreached.faces[i].low),
      highMm: r3(unreached.faces[i].high),
      area: r3(row.mm2),
    })),
  };
}

type Notes = Pick<typeof unreachedNotes, "ask" | "get" | "failure">;

/** What no side reaches of a part: asked of the core once for what it hangs on. Nothing where a turn does not count, or nothing is left. */
export async function noSideReaches(project: Project, model: PlacedModel, sides: readonly StepSide[], from?: Notes) {
  if (!hasTurnCounted([...sides])) return {};
  // Looked up here, not as a default: a list with no turn never reaches the notes.
  const notes = from ?? unreachedNotes;
  await notes.ask(project, model);
  const unreached = notes.get(project, model);
  if (unreached && unreached.faces.length > 0) return { noSideReaches: unreachedAs(unreached, hasSlantTurn(project)) };
  const failed = notes.failure(project, model);
  return failed ? { noSideReachesNote: `Not worked out: ${failed}` } : {};
}

/** For the answers about the stock worked out: what no side reaches of each part that has something, apart from them. */
export async function noSideReachesOfParts(project: Project, sides: readonly StepSide[], notes?: Notes) {
  if (!hasTurnCounted([...sides])) return {};
  const parts = [];
  for (const model of project.design?.models ?? []) {
    const said = await noSideReaches(project, model, sides, notes);
    if ("noSideReaches" in said) parts.push({ model: model.id, name: model.name, ...said.noSideReaches });
  }
  return parts.length > 0 ? { noSideReaches: parts } : {};
}

/** The part's shapes of a face among those named. One of a direction is of none, and the core says whether a step is built on it. */
const partsOf = (design: Pick<Design, "regions">, shapeIds: readonly number[]): DesignRegion[] => design.regions.filter((r) => r.feature !== undefined && shapeIds.includes(r.id) && faceOfShape(r.feature) !== null);

/** Shapes of two faces in one step are refused in words: a step holds shapes of one face. */
function oneFace(shapes: DesignRegion[]): string | null {
  const top = shapes.filter((r) => faceOfShape(r.feature) === "top").map((r) => r.id);
  const other = shapes.filter((r) => faceOfShape(r.feature) !== "top").map((r) => r.id);
  if (top.length === 0 || other.length === 0) return null;
  return `Shapes ${top.join(", ")} are of the part's face first up and shapes ${other.join(", ")} of its other face: a step holds shapes of one face. Make a step for each.`;
}

/** Whether the material stands on an edge where a step is cut: the side it is cut from has an edge up, or the shapes are of an edge. */
const standsOnEdge = (sides: readonly StepSide[], side: number, picked: readonly DesignRegion[]): boolean =>
  sides.some((s) => s.side === side && isEdgeFace(s.face)) || picked.some((r) => isEdgeShape(r.feature));

/** Where a new step on shapes goes, and why it is refused. */
export type Placing = { refused: string } | { index?: number };

/**
 * Where a new step on a part's shapes goes, as the page puts it: once a turn counts, to the side that has the shapes' face up, at the end
 * of that side's stretch (the first side for the face first up); `after` named by the agent is kept, and then the step may wait.
 * Refused, in the core's words (`partShapesTaken`), for a kind that cannot be built on a part's shapes where it stands.
 * Nothing changes for a list with no turn that counts or for shapes of no part.
 */
export function placeNewStep(type: StepType, design: Design, steps: readonly Step[], sides: readonly StepSide[], shapeIds: readonly number[], after?: string): Placing {
  const picked = partsOf(design, shapeIds);
  if (!hasTurnCounted([...sides])) return {};
  if (picked.length === 0) return placeAtSlant(type, design, steps, sides, shapeIds, after);
  const mixed = oneFace(picked);
  if (mixed) return { refused: mixed };
  // Never null: `partsOf` gives shapes of a face.
  const face = faceOfShape(picked[0].feature)!;
  const place = newStepPlace(sides, sidesWithFace(sides, face)[0] ?? null, design, [...shapeIds]);
  const standsOn = after === undefined ? (place.side ?? 1) : (sides.find((s) => s.stepId === after)?.side ?? 1);
  // The page's own control: a kind the core does not build on a part's shapes after a turn is refused in its words.
  const takes = partShapesTaken(type, standsOn > 1 || face !== "top", standsOnEdge(sides, standsOn, picked));
  if (!takes.ok) return { refused: takes.why };
  return after === undefined ? { index: place.index([...steps]) } : {};
}

/**
 * The same for shapes of a slant: to the end of the first side the bar is at their angle on, as the page puts it with the switch there.
 * Nothing changes where the shapes are of no one angle, or no side of the list is at it: the step goes to the end and waits.
 */
function placeAtSlant(type: StepType, design: Design, steps: readonly Step[], sides: readonly StepSide[], shapeIds: readonly number[], after?: string): Placing {
  const picked = design.regions.filter((r) => shapeIds.includes(r.id));
  const angles = new Set(picked.map((r) => (r.feature ? angleOfKey(r.feature.key) : null)));
  const [angle] = angles;
  if (angles.size !== 1 || angle === null || angle === undefined) return {};
  const there = sides.find((s) => s.face === null && s.angle !== undefined && coreAngle(s.angle) === angle);
  if (!there) return {};
  const standsOn = after === undefined ? there.side : (sides.find((s) => s.stepId === after)?.side ?? 1);
  const takes = partShapesTaken(type, standsOn > 1, false);
  if (!takes.ok) return { refused: takes.why };
  return after === undefined ? { index: newStepPlace(sides, there.side, design, shapeIds, steps).index(steps) } : {};
}

/** Why step_update cannot give a step these shapes: shapes of two faces, or a kind the core does not build on a part's shapes where the step stands. */
export function updateRefused(type: StepType, design: Design, sides: readonly StepSide[], stepId: string, shapeIds: readonly number[]): string | null {
  const picked = partsOf(design, shapeIds);
  if (picked.length === 0 || !hasTurnCounted([...sides])) return null;
  const mixed = oneFace(picked);
  if (mixed) return mixed;
  const afterTurn = (sides.find((s) => s.stepId === stepId)?.side ?? 1) > 1 || faceOfShape(picked[0].feature) !== "top";
  const side = sides.find((s) => s.stepId === stepId)?.side ?? 1;
  const takes = partShapesTaken(type, afterTurn, standsOnEdge(sides, side, picked));
  return takes.ok ? null : takes.why;
}

/** The steps of a project that wait, each with why: for a move of a step across a turn, which makes it wait. Nothing where none does. */
export async function waitingSteps(project: Project): Promise<{ waiting?: { id: string; name: string; says: string }[] }> {
  const { sides } = await sidesFor(project);
  const waiting = project.steps.flatMap((step) => {
    const waits = waitingFor(project, step, sides);
    return waits ? [{ id: step.id, name: step.name, says: waits.detail }] : [];
  });
  return waiting.length > 0 ? { waiting } : {};
}
