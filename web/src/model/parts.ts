// The parts of the models in use, as the reader gave them. A model is read
// once in a visit to the page: from the bytes it is brought in with, or from
// the store of models when a project that uses it is opened. Free of the
// window, the reader and the store, which it is given, so that it can be
// tested.

import type { ReadPart } from "./reader";

/** Said of a model that a project uses and the browser does not keep. */
export class MissingModel extends Error {
  constructor(public fingerprint: string) {
    super("This model is not kept in this browser.");
  }
}

/**
 * The parts of models, each read once. `read` reads a STEP file's bytes, `kept` gives the bytes kept under a fingerprint, or
 * undefined.
 */
export function createParts(read: (bytes: Uint8Array) => Promise<ReadPart>, kept: (fingerprint: string) => Promise<Uint8Array | undefined>) {
  const parts = new Map<string, Promise<ReadPart>>();

  function fresh(fingerprint: string, bytes?: Uint8Array): Promise<ReadPart> {
    const part = (async () => {
      const file = bytes ?? (await kept(fingerprint));
      if (!file) throw new MissingModel(fingerprint);
      return read(file);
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
