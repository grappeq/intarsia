// Making a part another size, about a point, through the core: as bringing a new version of its file made at that size
// (replace.ts), with one difference. The shapes are known to be the ones the part had, so the core scales the drawing's before it
// matches them to those found, and the steps keep them however much the part grew. What is typed in a step stays as it is, and a
// step whose tool no longer fits says so when it is built. Free of the window, the reader, the store and the core, which it is
// given, so that it can be tested.

import type { ScaledShape } from "../core/protocol";
import type { DesignRegion, FoundShape, PlacedModel, Project } from "../core/types";
import { normaliseDesign } from "../state/model";
import { bodyCount } from "./bodies";
import { sizeFault } from "./bring";
import { allShapesOf, isMatching, withMatched, type Rematched } from "./features";
import { stepsWithLevelsCarried } from "./levels";
import type { Found } from "./notes";
import { ownSize } from "./place";
import type { ReadPart } from "./reader";
import { keepStood, liftFrom, stoodBefore, type Stood } from "./putDown";
import { partWords, replacedWords, seenBy } from "./replace";
import { LEAST_SCALE, MOST_SCALE, scaleOf, withScale, type PartOf } from "./scaledPart";
import type { About } from "./turnPart";

/** What the core makes of a part's shapes at its new size: see `matchScaled`. */
export interface Rescaled {
  shapes: ScaledShape[];
  matches: (number | null)[];
  levels: [string, string[]][][];
}

/** What scaling a part works with. */
export interface Scaling {
  /** The part of a model kept, of the size asked for; undefined for one that is not kept here, and fails where it is and cannot be read. */
  partOf(of: PartOf): Promise<ReadPart | undefined>;
  /** The core's placing of a part made another size about a point: see `modelScaled`. `before` is the part as it is, `after` of the new size. */
  scaled(model: PlacedModel, before: ReadPart, after: ReadPart, scale: number, about: About, stands: boolean): Promise<{ placed: PlacedModel; about: About }>;
  /** The core's shapes of a part, and what it found that is none, placed as `placed` says. */
  features(part: ReadPart, placed: PlacedModel): Promise<Found>;
  /** The core's scaling of a part's present shapes and matching of them to those found: see `matchScaled`. */
  match(project: Project, old: ScaledShape[], found: FoundShape[], before: PlacedModel, after: PlacedModel, from: About, to: About): Promise<Rescaled>;
  /** The open project as it is now. */
  project(): Project;
  /** Changes the open project as one step of its drawing, and answers with it as it then is. */
  change(update: (project: Project) => Project): Promise<Project>;
}

/** What came of scaling a part. */
export type PartScaled =
  /**
   * The part is of the new size. `about` is where the point it was scaled about now is, to be given to the next scaling about the
   * same point; `what` what became of its shapes, as for a new file; `text` the notice of it, in short facts.
   */
  | { how: "scaled"; placed: PlacedModel; about: About; what: Rematched; notes: string[]; unreached?: number; text: string }
  /** The part is of that size already: nothing was changed. */
  | { how: "same"; placed: PlacedModel; about: About }
  /** The part, or the stock or the turns its shapes are seen by, was changed meanwhile, the part was taken away, or another project was opened: nothing was changed. */
  | { how: "dropped" }
  /** It could not be scaled: nothing was changed. */
  | { how: "failed"; why: string };

/** The least a lift is: the core's `SLACK` in `turn/place.rs`. A part lifted no more stands on the stock's bottom. */
const SLACK = 1e-6;

/** A scale without the last digits a sum or a division leaves, so that one size has one name. */
export const tidyScale = (scale: number): number => Math.round(scale * 1e9) / 1e9;

/** Why a part cannot be made `scale` times its file's size, or null where it can. */
export const scaleFault = (scale: number): string | null =>
  Number.isFinite(scale) && scale >= LEAST_SCALE && scale <= MOST_SCALE ? null : `A part can be ${LEAST_SCALE * 100}% to ${MOST_SCALE * 100}% of the size in its file.`;

const said = (error: unknown) => (error instanceof Error ? error.message : String(error));

/**
 * Makes part `modelId` `scale` times the size in its file, 1 being that size and not what it is now, with the point `about` of the
 * stock kept where it is. A part that stands on the stock's bottom stands on it after, and none goes below it. The side up, the
 * tilt, the turn and the body stay. One step to undo; none for the size it has. A part changed while this was under way is left as
 * it is, and so is one where the stock or the turns its shapes are seen by changed (`seenBy`).
 */
export async function scalePart(to: Scaling, modelId: number, scale: number, about: About): Promise<PartScaled> {
  const fault = scaleFault(scale);
  if (fault) return { how: "failed", why: fault };
  const wanted = tidyScale(scale);
  const project = to.project();
  const before = project.design?.models?.find((model) => model.id === modelId);
  if (!before || !project.design) return { how: "failed", why: `There is no part ${modelId}.` };
  if (wanted === scaleOf(before)) return { how: "same", placed: before, about };
  const was = JSON.stringify(before);
  const seen = seenBy(project);
  const drawing = normaliseDesign(project.design);
  const old = allShapesOf(drawing, modelId);
  let got: { placed: PlacedModel; about: About };
  let found: Found;
  let matched: Rescaled;
  let stood: Stood | undefined;
  let down = false;
  try {
    const [mine, part] = await Promise.all([to.partOf(before), to.partOf(withScale(before, wanted))]);
    if (!mine || !part) return { how: "failed", why: `The STEP file of "${before.name}" is not here. Bring it first.` };
    // Read less finely, a body with nothing to it could be left out, and the bodies after it be counted otherwise.
    if (bodyCount(mine) !== bodyCount(part)) return { how: "failed", why: `At this size not every body of "${before.name}" can be read.` };
    const size = sizeFault(ownSize(part, before.body, before));
    if (size) return { how: "failed", why: `"${before.name}" cannot be this size: ${size}.` };
    const lift = before.lift ?? 0;
    got = await to.scaled(before, mine, part, wanted, about, lift <= SLACK);
    // A part off the bottom, or put down on it by a scaling before this one, goes by how it lay before it was put down.
    stood = stoodBefore(project.id, before) ?? (lift > SLACK ? { lift, height: before.size[2] } : undefined);
    if (stood) {
      const share = (about[2] - lift) / before.size[2];
      const height = got.placed.size[2];
      const wants = liftFrom(stood, share, height);
      down = wants < -SLACK;
      const { lift: _core, ...rest } = got.placed;
      const now = wants > SLACK ? Math.round(wants * 1e9) / 1e9 : 0;
      got = { placed: now > 0 ? { ...rest, lift: now } : rest, about: [got.about[0], got.about[1], now + share * height] };
    }
    found = await to.features(part, got.placed);
    const shapes = old.map(({ outer, holes, feature }) => ({ outer, holes, feature: feature! }));
    matched = await to.match(project, shapes, found.shapes, before, got.placed, about, got.about);
    if (!isMatching(matched.matches, old.length, found.shapes.length) || matched.shapes.length !== old.length || matched.levels.length !== old.length)
      throw new Error("The core's matching of the part's shapes is not one to its shapes.");
  } catch (error) {
    return { how: "failed", why: said(error) };
  }
  // Of each outline, the key of each of its levels to its keys at the new size, also of one a step holds that is lost.
  const keys = new Map(old.flatMap((region, i) => (region.feature?.kind === "outline" ? [[region.id, new Map(matched.levels[i])] as const] : [])));
  const ids = old.map((region) => region.id).join(",");
  let what: Rematched | null = null;
  const after = await to.change((now) => {
    what = null;
    const there = now.design?.models?.find((model) => model.id === modelId);
    if (now.id !== project.id || !now.design || !there || JSON.stringify(there) !== was || seenBy(now) !== seen) return now;
    if (allShapesOf(now.design, modelId).map((region) => region.id).join(",") !== ids) return now;
    const laid = normaliseDesign(now.design);
    const placed = { ...laid, models: laid.models!.map((model) => (model.id === modelId ? got.placed : model)) };
    const written = withMatched(placed, modelId, matched.matches, found.shapes, now.steps);
    what = written.what;
    // A shape a step holds that is not found at this size is scaled all the same, so that it is known again at another.
    const lost = new Map(old.map((region, i) => [region.id, matched.shapes[i]] as const).filter(([id]) => written.what.lost.includes(id)));
    const regions = written.design.regions.map((region): DesignRegion => {
      const shape = lost.get(region.id);
      return shape ? { ...region, ...shape, feature: { ...shape.feature, lost: true } } : region;
    });
    return { ...now, design: { ...written.design, regions }, steps: stepsWithLevelsCarried(now.steps, keys) };
  });
  const done = what as Rematched | null;
  const placed = after.design?.models?.find((model) => model.id === modelId);
  if (!done || !placed || scaleOf(placed) !== wanted) return { how: "dropped" };
  if (down) keepStood(project.id, placed, stood!);
  return {
    how: "scaled",
    placed,
    about: got.about,
    what: done,
    notes: found.notes,
    ...(found.unreached !== undefined ? { unreached: found.unreached } : {}),
    text: replacedWords(placed.name, done, [...partWords(before, placed), ...(down ? ["put down on the stock's bottom"] : [])]),
  };
}
