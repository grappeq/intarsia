// The parts of the models in use, as the reader gave them. A model is read
// once in a visit to the page: from the bytes it is brought in with, or from
// the store of models when a project that uses it is opened. Free of the
// window, the reader and the store, which it is given, so that it can be
// tested.

import { Cancelled } from "../core/calls";
import { areStarts } from "./bodies";
import { areFaces } from "./faces";
import type { ReadPart, ReadProgress, ReadWatch } from "./reader";
import { partName, scaleOf, type PartName, type PartOf } from "./scaledPart";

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
  get(of: PartOf): Promise<ReadPart | undefined>;
  put(of: PartOf, part: ReadPart): Promise<unknown>;
}

/** True for what a part's `coarser` can be: bodies the part has, each with its angle. */
function areCoarser(value: unknown, bodies: number): boolean {
  return (
    Array.isArray(value) &&
    value.every((one) => !!one && Number.isInteger(one.body) && one.body >= 0 && one.body < bodies && Number.isFinite(one.angle) && one.angle > 0)
  );
}

/** True for what a part is: numbers by nines, a size, and faces that fit them where it has faces. What was kept by a version that held parts otherwise is not one. */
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
    (part.starts === undefined || areStarts(part.starts, part.triangles.length / 9)) &&
    (part.coarser === undefined || areCoarser(part.coarser, part.starts?.length ?? 1)) &&
    // A part read before the reader gave faces has none, and is one all the same.
    (part.faces === undefined || areFaces(part.faces, part.triangles.length / 9, part.starts))
  );
}

/**
 * A part as it is used: one that is a part, as it is; one that is a part but for its faces, without them, marked as having had them
 * set aside, so that it is used and kept, and not read again on every visit for faces that are made the same way each time. Undefined
 * for what is no part.
 */
export function usablePart(value: unknown): ReadPart | undefined {
  if (isPart(value)) return value;
  const part = value as ReadPart | null | undefined;
  if (!part || typeof part !== "object" || !("faces" in part)) return undefined;
  const { faces: _bad, ...rest } = part;
  return isPart(rest) ? { ...rest, facesSetAside: true } : undefined;
}

/**
 * The most parts of another size than their file's that are held for the visit: a part scaled again and again is another part each
 * time, and the one asked for longest ago goes. It is read again when it is wanted.
 */
export const MOST_SCALED = 6;

/**
 * The parts of models, each read once at each size it is wanted. `read` reads a STEP file's bytes into the part so many times its
 * size (`readScaled`), `kept` gives the bytes kept under a fingerprint, or undefined. With `cache`, a part read on an earlier visit is taken from there, and one read now is put there; a cache that fails
 * is as one that has nothing. `where` says where models are kept, for what is said of one that is not.
 *
 * A read may be watched (`ReadWatch`): told how far it is, and called off. It is one read for all who ask for the part while it
 * goes on, so it ends only when every one of them has called it off; one who asked without a signal never does.
 */
export function createParts(readFile: (bytes: Uint8Array, scale: number, watch?: ReadWatch) => Promise<ReadPart>, kept: (fingerprint: string) => Promise<Uint8Array | undefined>, cache?: PartCache, where?: () => string) {
  const parts = new Map<PartName, Promise<ReadPart>>();
  /** A read that goes on: who waits for it, and how to end it. */
  interface Reading {
    part?: Promise<ReadPart>;
    stop: AbortController;
    waiting: number;
    watchers: Set<(progress: ReadProgress) => void>;
    last?: ReadProgress;
  }
  const readings = new Map<PartName, Reading>();
  /** The reads that have given their part. */
  const given = new WeakSet<Promise<ReadPart>>();

  /** What one who asks for `part` is given: the part, or `Cancelled` as soon as they call it off. */
  function watched(name: PartName, part: Promise<ReadPart>, watch?: ReadWatch): Promise<ReadPart> {
    const reading = readings.get(name);
    if (!reading || reading.part !== part) return part;
    reading.waiting++;
    const signal = watch?.signal;
    const told = watch?.onProgress;
    if (told) {
      reading.watchers.add(told);
      if (reading.last) told(reading.last);
    }
    if (!signal) return part;
    return new Promise((resolve, reject) => {
      const done = () => {
        signal.removeEventListener("abort", off);
        if (told) reading.watchers.delete(told);
      };
      const off = () => {
        done();
        reject(new Cancelled());
        if (--reading.waiting > 0) return;
        // Forgotten at once: the same file brought again is read again.
        readings.delete(name);
        if (parts.get(name) === part) parts.delete(name);
        reading.stop.abort();
      };
      signal.addEventListener("abort", off);
      part.then(
        (made) => (done(), resolve(made)),
        (error: unknown) => (done(), reject(error)),
      );
    });
  }

  /** Puts a scaled part last, as the one asked for last, and lets go of those past the most. */
  function hold(of: PartOf, part: Promise<ReadPart>): void {
    const name = partName(of);
    if (scaleOf(of) !== 1) parts.delete(name);
    parts.set(name, part);
    const scaled = [...parts.keys()].filter((one) => one.includes("*"));
    for (const old of scaled.slice(0, -MOST_SCALED)) parts.delete(old);
  }

  function fresh(of: PartOf, bytes?: Uint8Array): Promise<ReadPart> {
    const { fingerprint } = of;
    const name = partName(of);
    const reading: Reading = { stop: new AbortController(), waiting: 0, watchers: new Set() };
    readings.set(name, reading);
    const watch: ReadWatch = {
      signal: reading.stop.signal,
      onProgress: (progress) => {
        reading.last = progress;
        for (const told of reading.watchers) told(progress);
      },
    };
    const part = (async () => {
      // Without a cache nothing is waited for: the store is asked at once.
      const before = cache ? usablePart(await cache.get(of).catch(() => undefined)) : undefined;
      if (before) return before;
      const file = bytes ?? (await kept(fingerprint));
      if (!file) throw new MissingModel(fingerprint, where?.());
      if (reading.stop.signal.aborted) throw new Cancelled();
      // Faces the reader made that are not what a part's faces are: left out, and the part used without them.
      const read = await readFile(file, scaleOf(of), watch);
      const made = usablePart(read) ?? read;
      // Not waited for: the part is there whether it is kept or not.
      void cache?.put(of, made).catch(() => undefined);
      return made;
    })();
    reading.part = part;
    const over = () => {
      if (readings.get(name) === reading) readings.delete(name);
    };
    part.then(over, over);
    void part.then(
      () => given.add(part),
      () => undefined,
    );
    hold(of, part);
    // A reading that fails is not kept, so that it is tried again when it is next asked for.
    part.catch(() => {
      if (parts.get(name) === part) parts.delete(name);
    });
    return part;
  }

  /** Whether the part is read and held, so that asking for it costs nothing. */
  const had = (of: PartOf): boolean => {
    const part = parts.get(partName(of));
    return !!part && given.has(part);
  };

  /**
   * The part of the model with this fingerprint, of this size, as a placed model names both. With `bytes`, the STEP file as it was brought in, it is read from them; without,
   * from the store of models, and it fails as a `MissingModel` when the store does not have it.
   */
  return Object.assign(partOf, { had });

  function partOf(of: PartOf, bytes?: Uint8Array, watch?: ReadWatch): Promise<ReadPart> {
    if (watch?.signal?.aborted) return Promise.reject(new Cancelled());
    const name = partName(of);
    const going = parts.get(name);
    if (!going) return watched(name, fresh(of, bytes), watch);
    hold(of, going);
    const joined = watched(name, going, watch);
    if (!bytes) return joined;
    // It was asked for a moment ago without its file, and the store may turn out to have none: with the file in hand it is read
    // from that.
    return joined.catch((error: unknown) => {
      if (!(error instanceof MissingModel)) throw error;
      const since = parts.get(name);
      return watched(name, since && since !== going ? since : fresh(of, bytes), watch);
    });
  }
}
