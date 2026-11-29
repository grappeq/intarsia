// The reader, the parts and the outlines the app works with: the ones that
// are free of the window, over the reader's worker, the browser's store of
// models and the core. The worker is not started until a part is asked for.

import { core } from "../core/client";
import * as models from "../storage/db";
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
