// The reader, the parts and the outlines the app works with: the ones that
// are free of the window, over the reader's worker, the browser's store of
// models and the core. The worker is not started until a part is asked for.

import { host, type Host } from "../agent/host";
import { core } from "../core/client";
import type { FoundShape, PlacedModel } from "../core/types";
import type { GivenPart } from "../core/protocol";
import * as models from "../storage/db";
import * as home from "../storage/home";
import { bodyRange, rangeOf } from "./bodies";
import type { Replacing } from "./replace";
import type { Bringing } from "./bring";
import { withGiven } from "./given";
import { forgetUnreadable } from "./maps";
import { featureMargin } from "./features";
import { createFeatureNotes, withSetAside, type Found } from "./notes";
import { createOutlines } from "./outlines";
import { rewriteShapes, type Writing, type Written } from "./rewrite";
import type { ReadPart } from "./reader";
import { dependencies } from "../../package.json";
import { createParts, MissingModel, type PartCache } from "./parts";
import { ANGLE, createReader, DEFLECTION, type ReaderWorker } from "./reader";

const reader = createReader(() => new Worker(new URL("./reader.worker.ts", import.meta.url), { type: "module" }) as unknown as ReaderWorker);

/** The largest a part's triangles may be to be kept from one visit to the next, bytes: a larger one is read again each visit. */
const MOST_KEPT = 64 * 1024 ** 2;

/**
 * How the app makes a part of what the reader gives and holds it: raised when that changes, so that parts kept before are read
 * anew. 3: a part has its faces.
 */
export const PART_MADE = 3;

/**
 * What a part is kept under beside its model: the model, the reader and its version, how finely it was asked to read, and how
 * the app makes and holds a part, so that a part made otherwise is never taken for it.
 */
export const partKey = (fingerprint: string, reader = dependencies["occt-wasm"]): string => `${fingerprint}|occt-wasm@${reader}|${DEFLECTION}|${ANGLE}|${PART_MADE}`;

/** The parts read on earlier visits, in the browser's store beside the models. */
const keptParts: PartCache = {
  get: async (fingerprint) => (await models.getPart<Parameters<PartCache["put"]>[1]>(partKey(fingerprint)))?.part,
  put: async (fingerprint, part) => {
    if (part.triangles.byteLength <= MOST_KEPT) await models.putPart({ key: partKey(fingerprint), fingerprint, added: Date.now(), part });
  },
};

// A model fetched from the place in use is kept in the browser under the name of its part in the open project.
home.nameModelsBy((fingerprint) => host()?.state().project.design?.models?.find((model) => model.fingerprint === fingerprint)?.name);

/** The part of a model: see `createParts`. A model the browser does not have is fetched from the place in use. */
export const partOf = createParts(
  (bytes) => reader.read(bytes),
  async (fingerprint) => (await home.models.get(fingerprint))?.bytes,
  keptParts,
  home.modelsWhere,
);

/** The part, its triangles and its faces, when the core is to be sent it with a question, and nothing when it holds it: see `withGiven`. */
const sent = (part: ReadPart, withPart: boolean): GivenPart | undefined => (withPart ? { triangles: part.triangles, ...(part.faces ? { faces: part.faces } : {}) } : undefined);

/** The outlines of placed models: see `createOutlines`. */
export const outlines = createOutlines(
  (fingerprint) => partOf(fingerprint),
  (part, model) => withGiven((withPart) => core.call("modelOutline", model.fingerprint, model, bodyRange(part, model.body), sent(part, withPart))),
);

/** The triangles of placed models as they stand, for showing them: nine numbers each, with the part at the stock's corner. */
export const meshes = createOutlines<Float32Array>(
  (fingerprint) => partOf(fingerprint),
  (part, model) => withGiven((withPart) => core.call("modelMesh", model.fingerprint, model, bodyRange(part, model.body), sent(part, withPart))),
);

/** The core's shapes of a part and what it found that is no shape, placed as `model` says, with open areas `margin` mm into the waste. */
async function featuresNoted(part: ReadPart, model: PlacedModel, margin: number): Promise<Found> {
  const found = await withGiven((withPart) => core.call("modelFeaturesNoted", model.fingerprint, model, bodyRange(part, model.body), margin, sent(part, withPart)));
  return withSetAside(found, part);
}

/** What the core found of the parts that is no shape, for their cards: kept for the visit, and asked for when a card wants them. */
export const featureNotes = createFeatureNotes(async (model) => featuresNoted(await partOf(model.fingerprint), model, featureMargin(host()?.state().tools ?? [])));

/** The core's shapes of a part, placed as `model` says, with open areas running `margin` mm into the waste. What it found that is no shape is kept beside, for the part's card. */
export async function featuresOf(part: ReadPart, model: PlacedModel, margin: number): Promise<FoundShape[]> {
  const found = await featuresNoted(part, model, margin);
  featureNotes.put(model, found);
  return found.shapes;
}

/** What `rewriteShapes` works with in the app: the reader, the core, the user's tool list for the margin, and the open project as `app` has it, changed as one step to undo. */
export function writingTo(app: Host): Writing {
  return {
    project: () => app.state().project,
    margin: () => featureMargin(app.state().tools),
    find: async (model, margin) => featuresOf(await partOf(model.fingerprint), model, margin),
    change: async (update) => (await app.apply({ type: "editDrawing", update })).project,
  };
}

/** Writes a part's shapes anew through the core, with `change` made to the part in the same step to undo: see `rewriteShapes`. */
export const rewriteFeatures = (app: Host, modelId: number, change?: (model: PlacedModel) => PlacedModel): Promise<Written> => rewriteShapes(writingTo(app), modelId, change);

/** Looks for a model again whose file has been brought: what could not be had of it is forgotten. */
export function lookAgain(fingerprint: string): void {
  forgetUnreadable(fingerprint);
  outlines.lookAgain(fingerprint);
  meshes.lookAgain(fingerprint);
  featureNotes.lookAgain(fingerprint);
}

/** What `replaceModel` works with in the app: as `bringingTo`, with the core's placing and matching for a new version of a part's file. */
export function replacingTo(app: Host): Replacing {
  const bringing = bringingTo(app);
  return {
    fingerprintOf: bringing.fingerprintOf,
    read: partOf,
    keep: bringing.keep,
    lookAgain,
    // Not kept here, in the browser or the place in use: undefined; any other failure is the reader's, and said.
    partOf: (fingerprint) => partOf(fingerprint).catch((error: unknown) => {
      if (error instanceof MissingModel) return undefined;
      throw error;
    }),
    // The triangles of the body placed, of the old file and of the new.
    refit: (placed, before, after, body) => core.call("modelRefitted", placed, rangeOf(before.triangles, bodyRange(before, placed.body)), rangeOf(after.triangles, bodyRange(after, body))),
    features: (part, placed) => featuresNoted(part, placed, featureMargin(app.state().tools)).then((found) => (featureNotes.put(placed, found), found)),
    match: (old, found) => core.call("matchFeatures", old, found),
    project: () => app.state().project,
    change: bringing.change,
  };
}

/** What `bringModel` works with in the app: the reader, the browser's store, the core, and the open project as `app` has it. */
export function bringingTo(app: Host): Bringing {
  return {
    fingerprintOf: (bytes) => core.call("modelFingerprint", bytes),
    read: partOf,
    has: models.hasModel,
    keep: (model) => models.putModel({ ...model, added: Date.now() }),
    project: () => app.state().project,
    change: async (update) => (await app.apply({ type: "editDrawing", update })).project,
    checks: (changed) => core.call("modelChecks", changed),
    features: (part, placed) => featuresOf(part, placed, featureMargin(app.state().tools)),
  };
}
