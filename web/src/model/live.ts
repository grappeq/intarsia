// The reader, the parts and the outlines the app works with: the ones that
// are free of the window, over the reader's worker, the browser's store of
// models and the core. The worker is not started until a part is asked for.

import type { Host } from "../agent/host";
import { core } from "../core/client";
import * as models from "../storage/db";
import type { Bringing } from "./bring";
import { createOutlines } from "./outlines";
import { createParts } from "./parts";
import { createReader, type ReaderWorker } from "./reader";

const reader = createReader(() => new Worker(new URL("./reader.worker.ts", import.meta.url), { type: "module" }) as unknown as ReaderWorker);

/** The part of a model: see `createParts`. */
export const partOf = createParts(
  (bytes) => reader.read(bytes),
  async (fingerprint) => (await models.getModel(fingerprint))?.bytes,
);

/** The outlines of placed models: see `createOutlines`. */
export const outlines = createOutlines(
  (fingerprint) => partOf(fingerprint),
  (part, model) => core.call("modelOutline", part.triangles, model),
);

/** The triangles of placed models as they stand, for showing them: nine numbers each, with the part at the stock's corner. */
export const meshes = createOutlines<Float32Array>(
  (fingerprint) => partOf(fingerprint),
  (part, model) => core.call("modelMesh", part.triangles, model),
);

/** Looks for a model again whose file has been brought: what could not be had of it is forgotten. */
export function lookAgain(fingerprint: string): void {
  outlines.lookAgain(fingerprint);
  meshes.lookAgain(fingerprint);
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
  };
}
