// The parts of the models in use, as the reader gave them. A model is read
// once in a visit to the page: from the bytes it is brought in with, or from
// the store of models when a project that uses it is opened. Free of the
// window, the reader and the store, which it is given, so that it can be
// tested.

import { areStarts } from "./bodies";
import type { ReadPart } from "./reader";

/** Said of a model that a project uses and that is not kept where the page keeps models: `where` ends the sentence. */
export class MissingModel extends Error {
  constructor(
    public fingerprint: string,
    where = "in this browser",
  ) {
    super(`This model is not kept ${where}.`);
  }
}

/**
 * Where parts that were read are kept from one visit to the next, so that a model is not read again, nor the reader fetched, each
 * time a project that uses it is opened. What it holds follows from the models and may be gone at any time.
 */
export interface PartCache {
  get(fingerprint: string): Promise<ReadPart | undefined>;
  put(fingerprint: string, part: ReadPart): Promise<unknown>;
}

/** True for what a part is: numbers by nines, and a size. What was kept by a version that held parts otherwise is not one. */
export function isPart(value: unknown): value is ReadPart {
  const part = value as Partial<ReadPart> | null | undefined;
  return (
    !!part &&
    part.triangles instanceof Float32Array &&
    part.triangles.length > 0 &&
    part.triangles.length % 9 === 0 &&
    Array.isArray(part.size) &&
    part.size.length === 3 &&
    part.size.every((mm) => typeof mm === "number" && Number.isFinite(mm)) &&
    typeof part.bodies === "number" &&
    typeof part.kinds === "object" &&
    part.kinds !== null &&
    (part.starts === undefined || areStarts(part.starts, part.triangles.length / 9))
  );
}

/**
 * The parts of models, each read once. `read` reads a STEP file's bytes, `kept` gives the bytes kept under a fingerprint, or
 * undefined. With `cache`, a part read on an earlier visit is taken from there, and one read now is put there; a cache that fails
 * is as one that has nothing. `where` says where models are kept, for what is said of one that is not.
 */
export function createParts(read: (bytes: Uint8Array) => Promise<ReadPart>, kept: (fingerprint: string) => Promise<Uint8Array | undefined>, cache?: PartCache, where?: () => string) {
  const parts = new Map<string, Promise<ReadPart>>();

  function fresh(fingerprint: string, bytes?: Uint8Array): Promise<ReadPart> {
    const part = (async () => {
      // Without a cache nothing is waited for: the store is asked at once.
      const before = cache ? await cache.get(fingerprint).catch(() => undefined) : undefined;
      if (isPart(before)) return before;
      const file = bytes ?? (await kept(fingerprint));
      if (!file) throw new MissingModel(fingerprint, where?.());
      const made = await read(file);
      // Not waited for: the part is there whether it is kept or not.
      void cache?.put(fingerprint, made).catch(() => undefined);
      return made;
    })();
    parts.set(fingerprint, part);
    // A reading that fails is not kept, so that it is tried again when it is next asked for.
    part.catch(() => {
      if (parts.get(fingerprint) === part) parts.delete(fingerprint);
    });
    return part;
  }

  /**
   * The part of the model with this fingerprint. With `bytes`, the STEP file as it was brought in, it is read from them; without,
   * from the store of models, and it fails as a `MissingModel` when the store does not have it.
   */
  return function partOf(fingerprint: string, bytes?: Uint8Array): Promise<ReadPart> {
    const going = parts.get(fingerprint);
    if (!going) return fresh(fingerprint, bytes);
    if (!bytes) return going;
    // It was asked for a moment ago without its file, and the store may turn out to have none: with the file in hand it is read
    // from that.
    return going.catch((error: unknown) => {
      if (!(error instanceof MissingModel)) throw error;
      const since = parts.get(fingerprint);
      return since && since !== going ? since : fresh(fingerprint, bytes);
    });
  };
}
