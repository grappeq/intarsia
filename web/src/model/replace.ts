// A new version of a part's STEP file: read and kept, the part placed so
// that the file's origin stays where it was in the stock, its shapes worked
// out for the new file and matched to the old, so that a step keeps a shape
// found again and says what it lost. Beside bringModel (bring.ts), as free of
// the window, the reader, the store and the core, which it is given.

import type { DesignRegion, FlatArea, FoundShape, PlacedModel, Project, Ring, Feature } from "../core/types";
import { modelBox } from "../state/arrange";
import { fmt, normaliseDesign } from "../state/model";
import { anglesAsked } from "./angleShapes";
import { bodyCount } from "./bodies";
import { bytesFault, sizeFault } from "./bring";
import { facesAsked } from "./facesUp";
import { allShapesOf, carrying, isMatching, NEAR, sameStanding, withMatched, type Rematched } from "./features";
import type { Found } from "./notes";
import { carriable, ownSize, turnedTo } from "./place";
import type { ReadPart } from "./reader";
import { scaleOf, withScale, type PartOf } from "./scaledPart";
import { stepsWithLevelsCarried } from "./levels";
import { stockOf } from "./undersideThickness";

/** What replacing a part's file works with. */
export interface Replacing {
  /** The core's fingerprint of a file's bytes. */
  fingerprintOf(bytes: Uint8Array): Promise<string>;
  /** The part of a STEP file, read from its bytes at the scale asked. */
  read(of: PartOf, bytes: Uint8Array): Promise<ReadPart>;
  /** Keeps a model in the store. The old one stays: undo brings it back. */
  keep(model: { fingerprint: string; name: string; bytes: Uint8Array }): Promise<unknown>;
  /** Forgets what could not be had of a model before, its outline, triangles and notes, so that they are asked for again. */
  lookAgain(fingerprint: string): void;
  /** The part of a model kept, of the size it is placed at; undefined for one that is not kept here, and fails where it is and cannot be read. */
  partOf(of: PartOf): Promise<ReadPart | undefined>;
  /** The core's placing of a part for the new file, `placed` as it lies for the old part `before`, of body `body` of the new file's part `after`: see `modelRefitted`. */
  refit(placed: PlacedModel, before: ReadPart, after: ReadPart, body: number | undefined): Promise<PlacedModel>;
  /** The core's shapes of a part, and what it found that is none, placed as `placed` says. */
  features(part: ReadPart, placed: PlacedModel): Promise<Found>;
  /** The core's matching of a part's present shapes to its new ones: see `matchFeatures`. */
  match(old: { outer: Ring; holes: Ring[]; feature: Feature }[], found: FoundShape[]): Promise<(number | null)[]>;
  /** The core's levels of an outline's new areas that levels `picked` of its old ones are, a key no new area is kept: see `carriedLevels`. */
  carryLevels(picked: string[], old: FlatArea[], found: FlatArea[]): Promise<string[]>;
  /** The open project as it is now. */
  project(): Project;
  /** Changes the open project as one step of its drawing, and answers with it as it then is. */
  change(update: (project: Project) => Project): Promise<Project>;
}

/**
 * By the id of each outline of the part found again, the key of each of its levels to the key of the new file's level that is it, as
 * the core matches them: by key, else by height and place. Every level of the outline, not only those picked when the file was
 * brought, so that the steps are carried as they are when the change is made. A level not found again keeps its key, and is lost. A
 * level now split by height is every one of its pieces.
 */
async function keysCarried(to: Replacing, old: DesignRegion[], matches: (number | null)[], found: FoundShape[]): Promise<Map<number, Map<string, string[]>>> {
  const out = new Map<number, Map<string, string[]>>();
  for (const [i, region] of old.entries()) {
    const j = matches[i];
    if (j === null || region.feature?.kind !== "outline") continue;
    const levels = [...new Set((region.feature.areas ?? []).map((area) => area.key).filter((key): key is string => !!key))];
    const by = new Map<string, string[]>();
    for (const key of levels) {
      // Every key the core gives: a level now split by height is each of its pieces.
      const now = await to.carryLevels([key], region.feature.areas ?? [], found[j].feature.areas ?? []);
      if (now.length > 0 && !(now.length === 1 && now[0] === key)) by.set(key, now);
    }
    if (by.size > 0) out.set(region.id, by);
  }
  return out;
}

/** What came of bringing a new version of a part's file. */
export type Replaced =
  /** The part is of the new file, with its shapes matched to the old. */
  | { how: "replaced"; placed: PlacedModel; what: Rematched; notes: string[]; unreached?: number; text: string }
  /** The file is the part's own: nothing changed. */
  | { how: "same"; text: string }
  /** The part was changed or taken away while the file was read, or what its shapes are seen by (`seenBy`), or another project was opened: nothing changed. The file is kept. */
  | { how: "dropped"; text: string };

/**
 * What of the project, beside the part itself, a part's shapes are worked out from: the faces and the angles it is seen from, by the
 * turns of the list and the shapes steps hold, and of the stock what those are measured by, the underside's heights by its thickness
 * and all the others by its size and the bar's shape. The face first up hangs on none of it. Shapes found for a project that says
 * another are of the stock as it was, and are not written.
 */
export function seenBy(project: Project): string {
  const [faces, angles] = [facesAsked(project).sort(), anglesAsked(project).sort((a, b) => a - b)];
  const stock = angles.length > 0 || faces.some((face) => face !== "bottom") ? [stockOf(project), project.base.bar ?? null] : faces.length > 0 ? project.base.thickness : null;
  return JSON.stringify([faces, angles, stock]);
}

/**
 * `wanted`, worked out for the part as it lay, `from`, moved, turned and lifted as the part was since, to where it lies, `to`: the
 * same rigid motion, about the middle of the part's box, carried to the new part's box.
 */
export function carriedPlacement(wanted: PlacedModel, from: PlacedModel, to: PlacedModel): PlacedModel {
  const carry = carrying(from, to);
  if (!carry) return wanted;
  const box = (m: PlacedModel) => {
    const turn = ((m.turn ?? 0) * Math.PI) / 180;
    const [sin, cos] = [Math.abs(Math.sin(turn)), Math.abs(Math.cos(turn))];
    return [m.size[0] * cos + m.size[1] * sin, m.size[0] * sin + m.size[1] * cos];
  };
  const [w, h] = box(wanted);
  const [[mx, my]] = carry({ outer: [[wanted.at[0] + w / 2, wanted.at[1] + h / 2]], holes: [] }).outer;
  const turned = turnedTo(wanted, (wanted.turn ?? 0) + (to.turn ?? 0) - (from.turn ?? 0));
  const [tw, th] = box(turned);
  const lift = (wanted.lift ?? 0) + (to.lift ?? 0) - (from.lift ?? 0);
  const { lift: _was, ...rest } = turned;
  return { ...rest, at: [mx - tw / 2, my - th / 2], ...(lift > 0 ? { lift } : {}) };
}

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

const mm = (value: number) => fmt(Math.round(value * 100) / 100);

/**
 * What a new file made of the part itself, in short facts: its size as it stands, where it was another, and how far its box moved
 * in the stock and its lift, where the core's placing changed them. Nothing for a part as it was.
 */
export function partWords(before: PlacedModel, after: PlacedModel): string[] {
  const [a, b] = [modelBox(before), modelBox(after)];
  const differs = (x: number, y: number) => Math.abs(x - y) > NEAR;
  const [width, height, tall] = [b[2] - b[0], b[3] - b[1], after.size[2]];
  const facts: string[] = [];
  if (differs(a[2] - a[0], width) || differs(a[3] - a[1], height) || differs(before.size[2], tall)) facts.push(`part now ${mm(width)} × ${mm(height)} × ${mm(tall)} mm`);
  if (differs(a[0], b[0]) || differs(a[1], b[1])) facts.push(`its box moved (${mm(b[0] - a[0])}, ${mm(b[1] - a[1])}) mm`);
  if (differs(before.lift ?? 0, after.lift ?? 0)) facts.push(`lift now ${mm(after.lift ?? 0)} mm`);
  return facts;
}

/**
 * The notice of a replacement, in short facts: what became of the part itself (`partWords`), then what of the shapes changed, how
 * many of those a step holds and cuts otherwise now, what came, and what was lost from steps or went.
 */
export function replacedWords(name: string, what: Rematched, part: readonly string[] = []): string {
  const facts = [
    ...part,
    what.changed.length > 0 ? `${count(what.changed.length, "shape")} changed` : null,
    what.inSteps.length > 0 ? `${what.inSteps.length} changed in steps` : null,
    what.added.length > 0 ? `${what.added.length} new` : null,
    what.lost.length > 0 ? `${what.lost.length} lost in steps` : null,
    what.gone.length > 0 ? `${what.gone.length} gone` : null,
  ].filter((fact): fact is string => fact !== null);
  return `${name}: ${what.changed.length + what.added.length + what.lost.length + what.gone.length > 0 ? facts.join(" · ") : [...part, "its shapes as they were"].join(" · ")}.`;
}

/** An error's words, without the full stop that the sentence round them gives. */
const words = (error: unknown) => (error instanceof Error ? error.message : String(error)).replace(/\.$/, "") + ".";

/** What is another way for a part the app makes another size itself (resizeMade.ts) than for a new version of a file. */
export interface ReplaceAs {
  /** The scale the new part is read and placed at. */
  scale: number;
  /** Where the part goes, of the core's placing of it (`wanted`, which keeps the file's origin) and the part as it was. Fails in words to leave all as it is. */
  place(wanted: PlacedModel, before: PlacedModel, project: Project): PlacedModel;
  /** The part's present shapes as they would be on the new part, which they are matched to those found by. */
  shapes(old: DesignRegion[], before: PlacedModel, wanted: PlacedModel, project: Project, found: readonly FoundShape[]): DesignRegion[];
  /** What is said where nothing was changed because something changed meanwhile: the part, or (`stale`) what its shapes are seen by. */
  dropped(stale: boolean): string;
}

/**
 * Brings a new version of the file of part `modelId`: the file is read and kept, and in one step of the drawing the part becomes of
 * it, placed so that the file's origin stays where it was in the stock, with side up, turn, lift, scale and body kept, where the new file
 * has that body: at 120 % the part is 1.2 times the new file's size; its shapes are worked out for the new file and matched to the old (`withMatched`). Only that part is replaced,
 * also where another part is of the same file. The old file stays kept, so that undo brings the old part back.
 *
 * Fails, with nothing changed, for a file too large, one that cannot be read, one whose part is no part to place, a part that is not
 * there, a placing the core cannot work out, and an answer of the core that is not one. Only where the part's present file is not
 * kept here is the new one placed by the corner of the part's box instead, which is said. Changes nothing for the part's own file, nor where the part was stood on another
 * side, made another body or of another file, or taken away, while the file was read: what it lay as then is not what it is. Nor
 * where the stock or the turns its shapes are seen by changed (`seenBy`). Fails too for a part made so small that the new file is
 * read too coarsely for all of its bodies: those after one left out would be counted otherwise, and the part be of another.
 */
export async function replaceModel(file: { name: string; bytes: Uint8Array }, modelId: number, to: Replacing, as?: ReplaceAs): Promise<Replaced> {
  const tooLarge = bytesFault(file.bytes.length);
  if (tooLarge) throw new Error(`${file.name} cannot be brought in: ${tooLarge}.`);
  const project = to.project();
  const before = project.design?.models?.find((model) => model.id === modelId);
  if (!before || !project.design) throw new Error(`There is no part ${modelId}.`);
  const fingerprint = await to.fingerprintOf(file.bytes);
  const scale = as?.scale ?? scaleOf(before);
  if (fingerprint === before.fingerprint && scale === scaleOf(before)) return { how: "same", text: `${file.name} is the file the part is of already: nothing changed.` };
  let part: ReadPart;
  let bodiesInFile: number;
  try {
    part = await to.read(withScale<PartOf>({ fingerprint }, scale), file.bytes);
    // Only a part smaller than its file is read less finely than the file is.
    bodiesInFile = scale < 1 ? bodyCount(await to.read({ fingerprint }, file.bytes)) : bodyCount(part);
  } catch (error) {
    const why = (error instanceof Error ? error.message : String(error)).replace(/^importStep:\s*/, "");
    throw new Error(`${file.name} could not be read as a STEP file: ${why}`);
  }
  if (bodiesInFile !== bodyCount(part))
    throw new Error(`${file.name} cannot be brought in at ${fmt(Math.round(scale * 10000) / 100)}% of its size: read for so small a part, not every body of it is there. Make the part larger first.`);
  const fault = sizeFault(part.size);
  if (fault) throw new Error(`${file.name} cannot be placed: ${fault}.`);
  await to.keep({ fingerprint, name: file.name, bytes: file.bytes });
  // What failed before of this file, in a project that lacked it, is asked for again, as on bringing it.
  to.lookAgain(fingerprint);

  // The body, where the new file has it; else all of it, which is said.
  const said: string[] = [];
  const bodies = bodyCount(part);
  const body = before.body !== undefined && before.body < bodies && bodies > 1 ? before.body : undefined;
  if (before.body !== undefined && body === undefined) said.push(bodies > 1 ? `The new file has ${bodies} bodies, and no body ${before.body + 1}: the part is all of them.` : "The new file has one body: the part is all of it.");
  const { body: _body, ...rest } = withScale(before, scale);
  const asked: PlacedModel = { ...rest, fingerprint, name: file.name, ...(body !== undefined ? { body } : {}), size: ownSize(part, body, before) };
  // Placed by the core so that the file's origin stays where it was. Only where the old file is not kept here, by the corner of its
  // box, which is said; any other failure stops it, in the core's words, with nothing changed.
  let wanted: PlacedModel;
  let was: ReadPart | undefined;
  try {
    was = await to.partOf(before);
  } catch (error) {
    throw new Error(`${file.name} was not brought in: the part's present file, ${before.name}, could not be read to place the new one by: ${words(error)}`);
  }
  if (!was) {
    wanted = asked;
    said.push(`The old file, ${before.name}, is not here: the part is placed by the corner of its box.`);
  } else {
    try {
      wanted = withScale({ ...(await to.refit(before, was, part, body)), fingerprint, name: file.name, ...(body !== undefined ? { body } : {}) }, scale);
    } catch (error) {
      throw new Error(`${file.name} was not brought in: the core could not place it as the old file lay: ${words(error)}`);
    }
    if (body === undefined) delete wanted.body;
  }
  if (as) wanted = as.place(wanted, before, project);
  const found = await to.features(part, wanted);
  const facts = partWords(before, wanted);
  const old = allShapesOf(project.design, modelId);
  const likely = as ? as.shapes(old, before, wanted, project, found.shapes) : old;
  const matches = await to.match(
    likely.map(({ outer, holes, feature }) => ({ outer, holes, feature: feature! })),
    found.shapes,
  );
  if (!isMatching(matches, old.length, found.shapes.length)) throw new Error("The core's matching of the part's shapes is not one to its shapes: nothing was changed.");
  const keys = await keysCarried(to, likely, matches, found.shapes);

  // The project as it is now: the part as it was asked about, or moved, turned or lifted since, with its shapes as they were.
  const seen = seenBy(project);
  let stale = false;
  let made: { placed: PlacedModel; what: Rematched } | null = null;
  const ids = old.map((region) => region.id).join(",");
  const after = await to.change((now) => {
    made = null;
    stale = false;
    const there = now.design?.models?.find((model) => model.id === modelId);
    if (now.id !== project.id || !now.design || !there || !sameStanding(there, before) || !carriable(before, there)) return now;
    stale = seenBy(now) !== seen;
    if (stale) return now;
    if (allShapesOf(now.design, modelId).map((region) => region.id).join(",") !== ids) return now;
    const next = carriedPlacement(wanted, before, there);
    const drawing = normaliseDesign(now.design);
    const placed = { ...drawing, models: drawing.models!.map((model) => (model.id === modelId ? next : model)) };
    const moved = found.shapes.map((shape) => {
      const carry = carrying(wanted, next);
      return carry ? carry(shape) : shape;
    });
    const { design, what } = withMatched(placed, modelId, matches, moved, now.steps);
    made = { placed: next, what };
    // A step keeps the levels it picked of an outline found again, as the new file has them.
    return { ...now, design, steps: stepsWithLevelsCarried(now.steps, keys) };
  });
  const done = made as { placed: PlacedModel; what: Rematched } | null;
  if (!done || after.design?.models?.find((model) => model.id === modelId)?.fingerprint !== fingerprint)
    return { how: "dropped", text: as ? as.dropped(stale) : `${file.name} was read and kept, but ${stale ? "the stock or the turns were" : "the part was"} changed meanwhile: it was not replaced. Bring it again to replace it.` };
  return {
    how: "replaced",
    placed: done.placed,
    what: done.what,
    notes: found.notes,
    ...(found.unreached !== undefined ? { unreached: found.unreached } : {}),
    text: [replacedWords(file.name, done.what, facts), ...said].join(" "),
  };
}
