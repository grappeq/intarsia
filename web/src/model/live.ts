// The reader, the parts and the outlines the app works with: the ones that
// are free of the window, over the reader's worker, the browser's store of
// models and the core. The worker is not started until a part is asked for.

import { host, type Host } from "../agent/host";
import coreBuild from "virtual:core-build";
import { core, newCore } from "../core/client";
import type { Face, FoundShape, PlacedModel, Project } from "../core/types";
import type { CoreApi, CoreMethod, GivenPart } from "../core/protocol";
import * as models from "../storage/db";
import * as home from "../storage/home";
import { bodyRange, rangeOf } from "./bodies";
import type { Replacing } from "./replace";
import type { Bringing } from "./bring";
import { withGiven } from "./given";
import { forgetUnreadable } from "./maps";
import { createKeptNotes, NOTES_MADE } from "./keptNotes";
import { createFeatureNotes, withSetAside, type Found } from "./notes";
import { createNotesSearch } from "./shapesSearch";
import { tasks } from "../state/tasks";
import { createOutlines } from "./outlines";
import { createGrooveLists } from "./grooves";
import { createUnreachedNotes } from "./unreached";
import { createShapesRun, type ShapesRun, type ShapesWatch } from "./shapesRun";
import { createUndersideKeeper, facesAsked, projectForFaces, projectForReach, withFacesFound } from "./undersides";
import { anglesAsked, createAngleKeeper, withAnglesFound } from "./angleShapes";
import { rewriteShapes, type Writing, type Written } from "./rewrite";
import type { ReadPart } from "./reader";
import { dependencies } from "../../package.json";
import { createParts, MissingModel, type PartCache } from "./parts";
import { ANGLE, createReader, DEFLECTION, type ReaderWorker } from "./reader";
import { withMade } from "./madeRead";
import { partName, readScaled, type PartOf } from "./scaledPart";
import { scalePart, type PartScaled, type Scaling } from "./scalePart";
import { turnPart, type About, type PartTurn, type Turning } from "./turnPart";
import type { Angles } from "./turnAngles";
import { writing, writingKey } from "./writing";

const reader = createReader(() => new Worker(new URL("./reader.worker.ts", import.meta.url), { type: "module" }) as unknown as ReaderWorker);

/** The largest a part's triangles may be to be kept from one visit to the next, bytes: a larger one is read again each visit. */
const MOST_KEPT = 64 * 1024 ** 2;

/**
 * How the app makes a part of what the reader gives and holds it: raised when that changes, so that parts kept before are read
 * anew. 3: a part has its faces. 4: a body with too many triangles is read coarser.
 */
export const PART_MADE = 4;

/**
 * What a part is kept under beside its model: the model and the part's scale (`partName`), the reader and its version, how finely
 * it was asked to read a part of its file's size, and how the app makes and holds a part, so that a part made otherwise is never taken for it.
 */
export const partKey = (of: PartOf, reader = dependencies["occt-wasm"]): string => `${partName(of)}|occt-wasm@${reader}|${DEFLECTION}|${ANGLE}|${PART_MADE}`;

/** What kept notes follow from, "" where the core is not known: see `createKeptNotes`. */
export const notesMadeBy = (build: string, reader = dependencies["occt-wasm"]): string => (build ? `occt-wasm@${reader}|${DEFLECTION}|${ANGLE}|${PART_MADE}|${NOTES_MADE}|${build}` : "");

/** The parts read on earlier visits, in the browser's store beside the models. */
const keptParts: PartCache = {
  get: async (of) => (await models.getPart<Parameters<PartCache["put"]>[1]>(partKey(of)))?.part,
  put: async (of, part) => {
    if (part.triangles.byteLength <= MOST_KEPT) await models.putPart({ key: partKey(of), fingerprint: of.fingerprint, added: Date.now(), part });
  },
};

// A model fetched from the place in use is kept in the browser under the name of its part in the open project.
home.nameModelsBy((fingerprint) => host()?.state().project.design?.models?.find((model) => model.fingerprint === fingerprint)?.name);

/** The part of a model: see `createParts`. A model the browser does not have is fetched from the place in use. */
export const partOf = createParts(
  withMade(readScaled((bytes, deflection, watch) => reader.read(bytes, deflection, watch))),
  async (fingerprint) => (await home.models.get(fingerprint))?.bytes,
  keptParts,
  home.modelsWhere,
);

/** The part, its triangles and its faces, when the core is to be sent it with a question, and nothing when it holds it: see `withGiven`. */
const sent = (part: ReadPart, withPart: boolean): GivenPart | undefined => (withPart ? { triangles: part.triangles, ...(part.faces ? { faces: part.faces } : {}) } : undefined);

/** The outlines of placed models: see `createOutlines`. */
export const outlines = createOutlines(
  partOf,
  (part, model) => withGiven((withPart) => core.call("modelOutline", partName(model), model, bodyRange(part, model.body), sent(part, withPart))),
);

/** The triangles of placed models as they stand, for showing them: nine numbers each, with the part at the stock's corner. */
export const meshes = createOutlines<Float32Array>(
  partOf,
  (part, model) => withGiven((withPart) => core.call("modelMesh", partName(model), model, bodyRange(part, model.body), sent(part, withPart))),
);

/** A question of a part's shapes: one of `run`, watched and able to be called off, where there is one. */
function askShapes<M extends CoreMethod>(run: ShapesRun | undefined, method: M, args: (withPart: boolean) => Parameters<CoreApi[M]>): Promise<ReturnType<CoreApi[M]>> {
  if (!run) return withGiven((withPart) => core.call(method, ...args(withPart)));
  return run.call((tag, onProgress) =>
    withGiven((withPart) => {
      run.stopped();
      return core.work(tag, onProgress, method, ...args(withPart));
    }),
  );
}

/** The core's shapes of a part and what it found that is no shape, placed as `model` says. */
async function featuresNoted(part: ReadPart, model: PlacedModel, run?: ShapesRun): Promise<Found> {
  const found = await askShapes(run, "modelFeaturesNoted", (withPart) => [partName(model), model, bodyRange(part, model.body), sent(part, withPart)]);
  return withSetAside(found, part);
}

/** The core's shapes of a part seen from `face`, the face first underneath or an edge, placed as `model` says, for the material of `project`. */
async function faceNoted(part: ReadPart, model: PlacedModel, project: Project, face: Face, run?: ShapesRun): Promise<Found> {
  const found = await askShapes(run, "modelFeaturesOfFace", (withPart) => [partName(model), model, bodyRange(part, model.body), projectForFaces(project), face, sent(part, withPart)]);
  return withSetAside(found, part);
}

/** The core's shapes of a part seen with the bar on the 4th axis turned to `angle`, placed as `model` says, for the bar of `project`. */
export async function angleNoted(part: ReadPart, model: PlacedModel, project: Project, angle: number, run?: ShapesRun): Promise<Found> {
  const found = await askShapes(run, "modelFeaturesOfAngle", (withPart) => [partName(model), model, bodyRange(part, model.body), projectForFaces(project), angle, sent(part, withPart)]);
  return withSetAside(found, part);
}

/** `angleNoted` of a model, its part read or kept. */
export const shapesOfAngle = async (model: PlacedModel, project: Project, angle: number): Promise<Found> => angleNoted(await partOf(model), model, project, angle);

/**
 * The core's shapes of a part and what it found that is no shape, with, for each face a turn of the open project brings up or a step
 * holds shapes of (the underside and the edges) and each slant angle of a bar on the axis, its shapes seen from there after those of the face first up. What a part's shapes are
 * written from.
 */
async function featuresBoth(part: ReadPart, model: PlacedModel, watch?: ShapesWatch): Promise<Found> {
  const project = host()?.state().project;
  const faces = project?.design ? facesAsked(project) : [];
  const angles = project?.design ? anglesAsked(project) : [];
  const run = watch && createShapesRun(watch, 1 + faces.length + angles.length, (tag) => core.cancel(tag));
  try {
    const top = await featuresNoted(part, model, run);
    const found = await withFacesFound(top, project ? faces.map((face) => [face, () => faceNoted(part, model, project, face, run)] as const) : [], project?.base.held === "axis");
    const all = await withAnglesFound(found, project ? angles.map((angle) => [angle, () => angleNoted(part, model, project, angle, run)] as const) : []);
    // A face or an angle that was called off is noted as one that could not be found: the whole is called off all the same.
    run?.stopped();
    return all;
  } finally {
    run?.end();
  }
}

/** The search for a part's notes where none are kept, in a core of its own so that nothing waits for it. */
const searchNotes = createNotesSearch({
  spawn: () => newCore(),
  part: (model) => partOf(model),
  ask: async (own, part, model, onProgress) => {
    const found = await withGiven((withPart) => own.work("shapes", onProgress, "modelFeaturesNoted", partName(model), model, bodyRange(part, model.body), sent(part, withPart)));
    return withSetAside(found, part);
  },
  tasks,
});

/** What the core found of the parts that is no shape, for their cards: kept for the visit and in the browser, and asked for when a card wants them. */
export const featureNotes = createFeatureNotes(searchNotes, createKeptNotes({ get: models.getPart, put: models.putNotes }, notesMadeBy(coreBuild)));

/** The core's shapes of a part, placed as `model` says. What it found that is no shape is kept beside, for the part's row in the layers. */
export async function featuresOf(part: ReadPart, model: PlacedModel, watch?: ShapesWatch): Promise<FoundShape[]> {
  const found = await featuresBoth(part, model, watch);
  featureNotes.put(model, found);
  return found.shapes;
}

/** What no side of the open project's list reaches of its parts: kept for the visit, asked for when wanted, and asked again when what it hangs on changes. */
export const unreachedNotes = createUnreachedNotes(async (project, model) => {
  const part = await partOf(model);
  return withGiven((withPart) => core.call("modelUnreached", partName(model), bodyRange(part, model.body), projectForReach(project), model.id, sent(part, withPart)));
});

/** The grooves of the parts on the 4th axis: see `createGrooveLists`. */
export const grooveLists = createGrooveLists(async (project, model) => {
  const part = await partOf(model);
  return withGiven((withPart) => core.call("modelGrooves", partName(model), bodyRange(part, model.body), { ...project, steps: [] }, model.id, sent(part, withPart)));
});

/** The pegs of the parts on the 4th axis, kept and asked for as the grooves are. */
export const pegLists = createGrooveLists(async (project, model) => {
  const part = await partOf(model);
  return withGiven((withPart) => core.call("modelPegs", partName(model), bodyRange(part, model.body), { ...project, steps: [] }, model.id, sent(part, withPart)));
});

/** What a thread on the bar's step comes to, of the part `model`. */
export const barThreadFacts = async (project: Project, model: PlacedModel, stepId: string) => {
  const part = await partOf(model);
  return withGiven((withPart) => core.call("barThreadFacts", partName(model), bodyRange(part, model.body), project, stepId, sent(part, withPart)));
};

/** The shapes of a part's other faces, the underside's and the edges', through the core, for the keeper of them (`createUndersideKeeper`). */
export const undersideKeeper = createUndersideKeeper(
  async (model, project, face) => (await faceNoted(await partOf(model), model, project, face)).shapes,
  (model, note) => featureNotes.say(model, note),
);

/** A part's shapes of the slant angles of a bar on the axis, through the core: see `createAngleKeeper`. */
export const angleKeeper = createAngleKeeper(
  async (model, project, angle) => (await shapesOfAngle(model, project, angle)).shapes,
  (model, note) => featureNotes.say(model, note),
);

/** What `rewriteShapes` works with in the app: the reader, the core, and the open project as `app` has it, changed as one step to undo. */
export function writingTo(app: Host): Writing {
  return {
    project: () => app.state().project,
    find: async (model) => featuresOf(await partOf(model), model),
    change: async (update) => (await app.apply({ type: "editDrawing", update })).project,
  };
}

/** Writes a part's shapes anew through the core, with `change` made to the part in the same step to undo: see `rewriteShapes`. */
export const rewriteFeatures = (app: Host, modelId: number, change?: (model: PlacedModel) => PlacedModel): Promise<Written> => rewriteShapes(writingTo(app), modelId, change);

/** What `turnPart` works with in the app: as `writingTo`, with the core's turning of a part about a point. */
export function turningTo(app: Host): Turning {
  return {
    ...writingTo(app),
    turned: async (model, angles, about, stands) => {
      const part = await partOf(model);
      return withGiven((withPart) => core.call("modelTurned", partName(model), model, bodyRange(part, model.body), angles, about, stands, sent(part, withPart)));
    },
  };
}

/** Turns a part of the open project to three angles about a point, as one step to undo, its row saying it is being written: see `turnPart`. */
export const turnPartIn = (app: Host, modelId: number, angles: Angles, about: About, down?: boolean): Promise<PartTurn> =>
  writing.during(writingKey(app.state().project.id, modelId), () => turnPart(turningTo(app), modelId, angles, about, down));

/** What `scalePart` works with in the app: as `replacingTo`, with the core's scaling of a part about a point and its matching of the shapes scaled. */
export function scalingTo(app: Host): Scaling {
  const { partOf, features, project, change } = replacingTo(app);
  return {
    partOf,
    features,
    project,
    change,
    scaled: (model, before, after, scale, about, stands) =>
      core.call("modelScaled", rangeOf(before.triangles, bodyRange(before, model.body)), rangeOf(after.triangles, bodyRange(after, model.body)), model, scale, about, stands),
    match: (project, old, found, before, after, from, to) => core.call("matchScaled", projectForFaces(project), old, found, before, after, from, to),
  };
}

/**
 * Makes a part of the open project `scale` times the size in its file, 1 being that size, with the point `about` of the stock, mm
 * from its lower left corner and above its bottom, kept where it is, as one step to undo, its row saying it is being written: see
 * `scalePart`.
 */
export const scalePartIn = (app: Host, modelId: number, scale: number, about: About): Promise<PartScaled> =>
  writing.during(writingKey(app.state().project.id, modelId), () => scalePart(scalingTo(app), modelId, scale, about));

/** Looks for a model again whose file has been brought: what could not be had of it is forgotten. */
export function lookAgain(fingerprint: string): void {
  forgetUnreadable(fingerprint);
  outlines.lookAgain(fingerprint);
  meshes.lookAgain(fingerprint);
  featureNotes.lookAgain(fingerprint);
  unreachedNotes.lookAgain();
  grooveLists.lookAgain();
  pegLists.lookAgain();
  undersideKeeper.again();
  angleKeeper.again();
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
    partOf: (of) => partOf(of).catch((error: unknown) => {
      if (error instanceof MissingModel) return undefined;
      throw error;
    }),
    // The triangles of the body placed, of the old file and of the new.
    refit: (placed, before, after, body) => core.call("modelRefitted", placed, rangeOf(before.triangles, bodyRange(before, placed.body)), rangeOf(after.triangles, bodyRange(after, body))),
    features: (part, placed) => featuresBoth(part, placed).then((found) => (featureNotes.put(placed, found), found)),
    match: (old, found) => core.call("matchFeatures", old, found),
    carryLevels: (picked, old, found) => core.call("carriedLevels", picked, old, found),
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
    features: (part, placed, watch) => featuresOf(part, placed, watch),
  };
}
