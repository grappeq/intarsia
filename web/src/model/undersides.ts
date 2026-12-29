// A part's shapes of the faces other than the first up: the one first underneath, and the four edges. Found and kept in the drawing
// beside those of the face first up, for as long as a turn that counts brings that face up in the list (`facesBroughtUp`). The underside's
// lie in the frame of the first lie, as every shape does; an edge's on its own page (`edgePage.ts`). Their keys say the face
// (`shapeFaces.ts`); their heights are mm above the bottom the material lies on with that face up, so they hang on the stock's size and
// on the part's place, which only the core works out (`modelFeaturesOfFace`), except where `carrying` and `withStockCarried` move them, which
// is held against the core by a test. Free of the window, the reader and the core, which it is given, so that it can be tested.

import type { DesignRegion, Design, Face, FoundShape, PlacedModel, Project, Step } from "../core/types";
import { isSuppressed, normaliseDesign } from "../state/model";
import { isTurn } from "../state/turn";
import { allShapesOf, movedFound, sameStanding, shapesOfFace, withFeatures } from "./features";
import { stanceOf } from "./stance";
import { facesAsked, facesBroughtUp } from "./facesUp";
import type { Found } from "./notes";
import { faceOfShape, faceSaid, isEdgeFace, isOtherFace, isUnderside } from "./shapeFaces";
import { stockOf } from "./undersideThickness";
import { cannotLayOver } from "./unlaid";

/** True where a turn over that counts stands in the list: one that is not suppressed. Only then does a part's underside come up. */
export const turnCounts = (steps: readonly Step[]): boolean => steps.some((step) => isTurn(step.task) && !isSuppressed(step, steps as Step[]));

/** True where a step holds a shape of a part's underside, whether or not a turn counts now. */
export function undersideHeld(project: Pick<Project, "design" | "steps">): boolean {
  const under = new Set((project.design?.regions ?? []).filter((region) => isUnderside(region.feature)).map((region) => region.id));
  return under.size > 0 && project.steps.some((step) => step.regionIds.some((id) => under.has(id)));
}

/** True where a part's shapes written anew are to have its underside found too: a turn over counts, or a step holds underside shapes that must be made of the new file. */
export const undersideAsked = (project: Pick<Project, "design" | "steps">): boolean => turnCounts(project.steps) || undersideHeld(project);

export { facesAsked };

/**
 * The project as the core is sent it to lay a part over: the material's size, the parts as placed and
 * the list's turns, and nothing of the drawing's shapes or the other steps, which a large project has many of and these calls do not
 * read. The same project where it has no drawing.
 */
export function projectForFaces(project: Project): Project {
  const design = project.design ? { ...project.design, regions: [], layers: undefined } : null;
  return { ...project, steps: project.steps.filter((step) => isTurn(step.task)), design };
}

/** The same, to say what no side reaches: with the lathe profiles too, whose stretches are reached all round. */
export function projectForReach(project: Project): Project {
  return { ...projectForFaces(project), steps: project.steps.filter((step) => isTurn(step.task) || step.task.type === "lathe") };
}

/** The words for a face's shapes that could not be found; `onAxis` of a bar on the 4th axis, which has no edge. */
export const faceFailed = (face: Face, onAxis = false): string => `The part's shapes seen from ${faceSaid(face, onAxis)} could not be found`;

/** The words for an underside that could not be found. */
export const UNDERSIDE_FAILED = faceFailed("bottom");

/**
 * What the core found of a part, with, where `askUnderside` is given (a turn over counts in the list, and there is a drawing for the
 * material's size), its shapes seen from the face first underneath after those of the face first up. What it found that is no shape
 * is the face first up's, and so is `unreached`. When the underside cannot be found, the part is left with the shapes of the face
 * first up, and that is said as a note.
 */
export async function withUndersideFound(top: Found, askUnderside: (() => Promise<Found>) | null): Promise<Found> {
  return withFacesFound(top, askUnderside ? [["bottom", askUnderside]] : []);
}

/**
 * What the core found of a part, with the shapes of each face in `asks` (a way to ask, for each) after those of the face first up, in
 * the order given. A face that cannot be found, as an edge a part does not stand inside, is left out and said as a note, in the core's
 * words, and the others are still given. What it found that is no shape is the face first up's. `onAxis` says the material is held on
 * the 4th axis, for the words of the note.
 */
export async function withFacesFound(top: Found, asks: readonly (readonly [Face, () => Promise<Found>])[], onAxis = false): Promise<Found> {
  let found = top;
  for (const [face, ask] of asks) {
    try {
      const there = await ask();
      found = { ...found, shapes: [...found.shapes, ...there.shapes.filter((shape) => faceOfShape(shape.feature) === face)] };
    } catch (error) {
      const note = `${faceFailed(face, onAxis)}: ${(error instanceof Error ? error.message : String(error)).replace(/\.$/, "")}.`;
      found = { ...found, notes: [...found.notes, note], passing: [...(found.passing ?? []), note] };
    }
  }
  return found;
}

/** The shapes found of the face first up only: what the notes of a part, which say what is of its top, are worked out from. */
export const topFound = (found: Found): Found => ({ ...found, shapes: found.shapes.filter((shape) => !isOtherFace(shape.feature)) });

/**
 * The drawing with a part's shapes of the face first underneath written anew from `found`, its shapes of that face, and those of the
 * face first up left as they are. A shape keeps its id by its key, as `withFeatures` has it. For a drawing that is not scaled or
 * mirrored (`normaliseDesign`). The same drawing where nothing of the part changes.
 */
export function withUndersideWritten(design: Design, modelId: number, found: readonly FoundShape[], steps: readonly Pick<Step, "regionIds">[]): Design {
  return withFaceWritten(design, modelId, "bottom", found, steps);
}

/** `withUndersideWritten` for any face other than the first: the part's shapes of every other face are left as they are. */
export function withFaceWritten(design: Design, modelId: number, face: Face, found: readonly FoundShape[], steps: readonly Pick<Step, "regionIds">[]): Design {
  const kept = allShapesOf(design, modelId)
    .filter((region) => faceOfShape(region.feature) !== face && !region.feature!.lost)
    .map((region): FoundShape => ({ outer: region.outer, holes: region.holes, feature: region.feature! }));
  const next = withFeatures(design, modelId, [...kept, ...found.filter((shape) => faceOfShape(shape.feature) === face)], steps);
  return JSON.stringify(allShapesOf(next, modelId)) === JSON.stringify(allShapesOf(design, modelId)) ? design : next;
}

/**
 * The project with the underside shapes `found` for the part as it was placed, `before`, written for the part as it is now: carried
 * if it was moved, turned or lifted meanwhile. Null when the part is gone, stands another way, or the project is another.
 */
export function withUndersideFor(project: Project, into: string, before: PlacedModel, found: readonly FoundShape[]): Project | null {
  return withFaceFor(project, into, before, "bottom", found);
}

/**
 * `withUndersideFor` for any face other than the first. The shapes of an edge are carried by a part's move or lift, but not by a turn
 * in its place, which gives it other shapes: found for a part that was turned meanwhile they are not written, and asked for again.
 */
export function withFaceFor(project: Project, into: string, before: PlacedModel, face: Face, found: readonly FoundShape[]): Project | null {
  const now = project.design?.models?.find((model) => model.id === before.id);
  if (project.id !== into || !project.design || !now || !sameStanding(now, before)) return null;
  if (isEdgeFace(face) && (now.turn ?? 0) !== (before.turn ?? 0)) return null;
  const design = withFaceWritten(normaliseDesign(project.design), now.id, face, movedFound(found, before, now), project.steps);
  return design === project.design || JSON.stringify(design) === JSON.stringify(project.design) ? project : { ...project, design };
}

/**
 * The project with the shapes of the faces that no turn that counts brings up taken out of the drawing, those no step holds: those a
 * step holds stay as they are. The same project where there is nothing to take out, as every project with no turn that was never
 * turned.
 */
export function withUndersideTrimmed(project: Project): Project {
  const design = project.design;
  if (!design) return project;
  const brought = facesBroughtUp(project.steps);
  const used = new Set(project.steps.flatMap((step) => step.regionIds));
  // A shape of a direction is of no face that a turn brings up: it stays.
  const trimmed = (region: DesignRegion): boolean => {
    const face = faceOfShape(region.feature);
    return face !== null && face !== "top" && !brought.includes(face) && !used.has(region.id);
  };
  const regions = design.regions.filter((region) => !trimmed(region));
  return regions.length === design.regions.length ? project : { ...project, design: { ...design, regions } };
}

/**
 * What the keeper says of a part and a face: its shapes of that face are wanted, because the list has a turn that brings the face up,
 * the part can be laid so, and the drawing has none of them yet (or only shapes marked lost, which found again are written as they
 * were not). The underside is not asked of a part that cannot be laid over; an edge is asked of any part, so that where the part does
 * not stand inside the material the core says why, as a note of the part.
 */
export function faceWanted(project: Project, model: Pick<PlacedModel, "id" | "lift" | "size">, face: Face): boolean {
  return !!project.design && facesBroughtUp(project.steps).includes(face) && !(face === "bottom" && cannotLayOver(model, project.base.thickness)) && !shapesOfFace(project.design, model.id, face).some((region) => !region.feature!.lost);
}

/** `faceWanted` for the underside. */
export const undersideWanted = (project: Project, model: Pick<PlacedModel, "id" | "lift" | "size">): boolean => faceWanted(project, model, "bottom");

/**
 * Keeps the shapes of a project's parts of the faces a turn brings up, for each part that has none of a face: when a turn first brings
 * a face up in a list with parts (or a file is opened that has none of them), each such part's shapes of that face are found through
 * the core (`find`) and written, quietly, with no step to undo. A part that has them is not asked about: their heights follow the
 * stock's size in the change that changes it (`withStockCarried`), and its move or lift in the change that moves it, so that none is
 * ever stale. An answer found for another size of the stock than now is not written, and asked again. Asked again only where
 * something it depends on changed; one that failed is not asked again until then, and is said once to `failed`. `look` is called with
 * the open project each time it changes, and with how to change it, and answers with the writings it began.
 */
export function createUndersideKeeper(find: (model: PlacedModel, project: Project, face: Face) => Promise<FoundShape[]>, failed?: (model: PlacedModel, message: string) => void) {
  /** By project, part and face: how many times shapes came of asking, so that an ask made again after an undo or a change back is not taken for one made. */
  const rev = new Map<string, number>();
  const tried = new Set<string>();
  function look(project: Project, apply: (update: (project: Project) => Project) => void): Promise<void>[] {
    const design = project.design;
    if (!design) return [];
    const brought = facesBroughtUp(project.steps);
    if (brought.length === 0) return [];
    return (design.models ?? []).flatMap((model) =>
      brought.flatMap((face) => {
        if (!faceWanted(project, model, face)) return [];
        const stamp = `${project.id}|${model.id}|${face}`;
        // The underside hangs on the thickness alone, an edge's page on the stock's size and the part's turn too.
        const stock = face === "bottom" ? [project.base.thickness] : stockOf(project);
        const asked = `${stamp}|${rev.get(stamp) ?? 0}|${stock.join(",")}|${JSON.stringify([model.fingerprint, model.body, stanceOf(model), model.at, model.turn, model.lift, model.size])}`;
        if (tried.has(asked)) return [];
        tried.add(asked);
        const into = project.id;
        return [
          find(model, project, face).then(
            (found) => {
              apply((now) => (stock.join(",") === (face === "bottom" ? [now.base.thickness] : stockOf(now)).join(",") ? (withFaceFor(now, into, model, face, found) ?? now) : now));
              // Shapes came: asked again only for what changes after, or lacks them again, as after an undo. None came: not asked again.
              if (found.some((shape) => faceOfShape(shape.feature) === face)) rev.set(stamp, (rev.get(stamp) ?? 0) + 1);
            },
            // Kept as tried: the same ask is not made again, and the part's card says so once.
            (error: unknown) => failed?.(model, `${faceFailed(face, project.base.held === "axis")}: ${(error instanceof Error ? error.message : String(error)).replace(/\.$/, "")}.`),
          ),
        ];
      }),
    );
  }
  /** Forgets what failed, so that it is asked again: for when a model's file has been brought. */
  return Object.assign(look, { again: () => tried.clear() });
}
