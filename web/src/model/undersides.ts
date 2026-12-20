// A part's shapes of the face first underneath: found and kept in the drawing beside those of the face first up, for as long as a
// turn over that counts brings that face up in the list. They lie in the frame of the first lie, as every shape does; their keys say
// the face (`shapeFaces.ts`); their heights are mm above the bottom the material lies on with that face up, so they hang on the
// stock's thickness and on the part's lift, which only the core works out (`modelFeaturesOfFace`), except where `carrying` moves a part,
// which is held against the core by a test. Free of the window, the reader and the core, which it is given, so that it can be tested.

import type { Design, FoundShape, PlacedModel, Project, Step } from "../core/types";
import { isSuppressed, normaliseDesign } from "../state/model";
import { isTurn } from "../state/turn";
import { allShapesOf, movedFound, sameStanding, undersideOf, withFeatures } from "./features";
import type { Found } from "./notes";
import { isUnderside } from "./shapeFaces";

/** True where a turn over that counts stands in the list: one that is not suppressed. Only then does a part's underside come up. */
export const turnCounts = (steps: readonly Step[]): boolean => steps.some((step) => isTurn(step.task) && !isSuppressed(step, steps as Step[]));

/**
 * The project as the core is sent it to lay a part over or to say what no side reaches: the material's size, the parts as placed and
 * the list's turns, and nothing of the drawing's shapes or the other steps, which a large project has many of and these calls do not
 * read. The same project where it has no drawing.
 */
export function projectForFaces(project: Project): Project {
  const design = project.design ? { ...project.design, regions: [], layers: undefined } : null;
  return { ...project, steps: project.steps.filter((step) => isTurn(step.task)), design };
}

/** The words for an underside that could not be found. */
export const UNDERSIDE_FAILED = "The part's shapes seen from the face first underneath could not be found";

/**
 * What the core found of a part, with, where `askUnderside` is given (a turn over counts in the list, and there is a drawing for the
 * material's size), its shapes seen from the face first underneath after those of the face first up. What it found that is no shape
 * is the face first up's, and so is `unreached`. When the underside cannot be found, the part is left with the shapes of the face
 * first up, and that is said as a note.
 */
export async function withUndersideFound(top: Found, askUnderside: (() => Promise<Found>) | null): Promise<Found> {
  if (!askUnderside) return top;
  try {
    const under = await askUnderside();
    return { ...top, shapes: [...top.shapes, ...under.shapes.filter((shape) => isUnderside(shape.feature))] };
  } catch (error) {
    return { ...top, notes: [...top.notes, `${UNDERSIDE_FAILED}: ${(error instanceof Error ? error.message : String(error)).replace(/\.$/, "")}.`] };
  }
}

/** The shapes found of the face first up only: what the notes of a part, which say what is of its top, are worked out from. */
export const topFound = (found: Found): Found => ({ ...found, shapes: found.shapes.filter((shape) => !isUnderside(shape.feature)) });

/**
 * The drawing with a part's shapes of the face first underneath written anew from `found`, its shapes of that face, and those of the
 * face first up left as they are. A shape keeps its id by its key, as `withFeatures` has it. For a drawing that is not scaled or
 * mirrored (`normaliseDesign`). The same drawing where nothing of the part changes.
 */
export function withUndersideWritten(design: Design, modelId: number, found: readonly FoundShape[], steps: readonly Pick<Step, "regionIds">[]): Design {
  const tops = allShapesOf(design, modelId)
    .filter((region) => !isUnderside(region.feature) && !region.feature!.lost)
    .map((region): FoundShape => ({ outer: region.outer, holes: region.holes, feature: region.feature! }));
  const next = withFeatures(design, modelId, [...tops, ...found.filter((shape) => isUnderside(shape.feature))], steps);
  return JSON.stringify(allShapesOf(next, modelId)) === JSON.stringify(allShapesOf(design, modelId)) ? design : next;
}

/**
 * The project with the underside shapes `found` for the part as it was placed, `before`, written for the part as it is now: carried
 * if it was moved, turned or lifted meanwhile. Null when the part is gone, stands another way, or the project is another.
 */
export function withUndersideFor(project: Project, into: string, before: PlacedModel, found: readonly FoundShape[]): Project | null {
  const now = project.design?.models?.find((model) => model.id === before.id);
  if (project.id !== into || !project.design || !now || !sameStanding(now, before)) return null;
  const design = withUndersideWritten(normaliseDesign(project.design), now.id, movedFound(found, before, now), project.steps);
  return design === project.design || JSON.stringify(design) === JSON.stringify(project.design) ? project : { ...project, design };
}

/**
 * The project with the underside shapes that no step holds taken out of the drawing, for a list that no longer has a turn that
 * counts: those a step holds stay as they are. The same project where there is nothing to take out, as every project with no turn
 * that was never turned.
 */
export function withUndersideTrimmed(project: Project): Project {
  const design = project.design;
  if (!design || turnCounts(project.steps) || !design.regions.some((region) => isUnderside(region.feature))) return project;
  const used = new Set(project.steps.flatMap((step) => step.regionIds));
  const regions = design.regions.filter((region) => !isUnderside(region.feature) || used.has(region.id));
  return regions.length === design.regions.length ? project : { ...project, design: { ...design, regions } };
}

/** What the keeper says of a part: its underside is wanted, because the list has a turn that counts and the drawing lacks it or has it for another thickness. */
export function undersideWanted(project: Project, model: Pick<PlacedModel, "id">, foundFor: number | undefined): boolean {
  if (!project.design || !turnCounts(project.steps)) return false;
  const has = undersideOf(project.design, model.id).length > 0;
  return !has || (foundFor !== undefined && foundFor !== project.base.thickness);
}

/**
 * Keeps the undersides of a project's parts: when a turn over first counts in a list with parts, or the stock's thickness changes
 * (their heights hang on it), each part's underside is found through the core (`find`) and written, quietly, with no step to undo.
 * Asked again only where something it depends on changed; one that failed is not asked again until then. `look` is called with the
 * open project each time it changes, and with how to change it, and answers with the writings it began.
 */
export function createUndersideKeeper(find: (model: PlacedModel, project: Project) => Promise<FoundShape[]>) {
  /** By project and part: the thickness its underside shapes were found for. Taken to be the present one for a project opened with them. */
  const foundFor = new Map<string, number>();
  /** By project and part: how many times shapes came of asking, so that an ask made again after an undo or a change back is not taken for one made. */
  const rev = new Map<string, number>();
  const tried = new Set<string>();
  function look(project: Project, apply: (update: (project: Project) => Project) => void): Promise<void>[] {
    const design = project.design;
    if (!design || !turnCounts(project.steps)) return [];
    return (design.models ?? []).flatMap((model) => {
      const stamp = `${project.id}|${model.id}`;
      if (undersideOf(design, model.id).length > 0 && !foundFor.has(stamp)) foundFor.set(stamp, project.base.thickness);
      if (!undersideWanted(project, model, foundFor.get(stamp))) return [];
      const thickness = project.base.thickness;
      const asked = `${stamp}|${rev.get(stamp) ?? 0}|${thickness}|${JSON.stringify([model.fingerprint, model.body, model.up, model.at, model.turn, model.lift, model.size])}`;
      if (tried.has(asked)) return [];
      tried.add(asked);
      const into = project.id;
      return [
        find(model, project).then(
          (found) => {
            apply((now) => (now.base.thickness === thickness ? (withUndersideFor(now, into, model, found) ?? now) : now));
            // Shapes came: asked again only for what changes after, or lacks them again, as after an undo. None came: not asked again.
            if (found.some((shape) => isUnderside(shape.feature))) {
              foundFor.set(stamp, thickness);
              rev.set(stamp, (rev.get(stamp) ?? 0) + 1);
            }
          },
          // Kept as tried: the same ask is not made again.
          () => undefined,
        ),
      ];
    });
  }
  /** Forgets what failed, so that it is asked again: for when a model's file has been brought. */
  return Object.assign(look, { again: () => tried.clear() });
}
