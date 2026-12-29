import { describe, expect, it } from "vitest";
import { Cancelled } from "../core/calls";
import { createParts, isPart, MissingModel, type PartCache } from "./parts";
import type { ReadPart, ReadWatch } from "./reader";

const fp = (digit: string) => digit.repeat(64);
const of = (digit: string, scale?: number) => ({ fingerprint: fp(digit), scale });
const bytesOf = (text: string) => new TextEncoder().encode(text);
/** A part for the test, which says what it was read from. */
const partFrom = (bytes: Uint8Array): ReadPart => ({ triangles: new Float32Array(9), size: [bytes.length, 1, 1], bodies: 1, kinds: {} });

/** A reader and a store for the test, which count what is asked of them. */
function world(kept: Record<string, Uint8Array> = {}) {
  const reads: Uint8Array[] = [];
  let failing = 0;
  const gates: (() => void)[] = [];
  let held = false;
  const partOf = createParts(
    async (bytes) => {
      reads.push(bytes);
      if (failing > 0) {
        failing--;
        throw new Error("the reader fell over");
      }
      return partFrom(bytes);
    },
    async (fingerprint) => {
      if (held) await new Promise<void>((go) => gates.push(go));
      return kept[fingerprint];
    },
  );
  return {
    partOf,
    reads,
    kept,
    failNext: (times = 1) => (failing = times),
    /** Makes the store wait to be let go before it answers. */
    hold: () => (held = true),
    letGo: () => gates.splice(0).forEach((go) => go()),
  };
}

describe("the part of a model", () => {
  it("is read from the bytes it is brought with, once", async () => {
    const w = world();
    const first = w.partOf(of("a"), bytesOf("abc"));
    const second = w.partOf(of("a"), bytesOf("abc"));
    expect((await first).size[0]).toBe(3);
    expect(await second).toBe(await first);
    expect(await w.partOf(of("a"))).toBe(await first);
    expect(w.reads.length).toBe(1);
  });

  it("is read from the store when no bytes are given", async () => {
    const w = world({ [fp("a")]: bytesOf("kept!") });
    expect((await w.partOf(of("a"))).size[0]).toBe(5);
    expect(w.reads.length).toBe(1);
  });

  it("is missing when the store has no such model, and is looked for again when next asked for", async () => {
    const w = world();
    const failed = await w.partOf(of("a")).catch((error: unknown) => error);
    expect(failed).toBeInstanceOf(MissingModel);
    expect((failed as MissingModel).fingerprint).toBe(fp("a"));
    expect(w.reads.length).toBe(0);
    // The model has been brought since.
    w.kept[fp("a")] = bytesOf("abc");
    expect((await w.partOf(of("a"))).size[0]).toBe(3);
  });

  it("is missing from where models are kept, which is said", async () => {
    const partOf = createParts(async (bytes) => partFrom(bytes), async () => undefined, undefined, () => "on the server");
    await expect(partOf(of("a"))).rejects.toThrow("This model is not kept on the server.");
    expect(new MissingModel(fp("a")).message).toBe("This model is not kept in this browser.");
  });

  it("is read again after a reading that failed", async () => {
    const w = world({ [fp("a")]: bytesOf("abc") });
    w.failNext();
    await expect(w.partOf(of("a"))).rejects.toThrow("the reader fell over");
    expect((await w.partOf(of("a"))).size[0]).toBe(3);
    expect(w.reads.length).toBe(2);
  });

  it("is read from the file in hand when it was asked for a moment before without it, and the store has none", async () => {
    const w = world();
    w.hold();
    // The drawing asks for a part that is placed; its file is dropped before the store has answered.
    const drawn = w.partOf(of("a")).catch((error: unknown) => error);
    const brought = w.partOf(of("a"), bytesOf("abcd"));
    const again = w.partOf(of("a"), bytesOf("abcd"));
    w.letGo();
    expect(await drawn).toBeInstanceOf(MissingModel);
    expect((await brought).size[0]).toBe(4);
    expect(await again).toBe(await brought);
    expect(w.reads.length).toBe(1);
  });

  it("fails with the file in hand as it did without, when the reading is what failed", async () => {
    const w = world({ [fp("a")]: bytesOf("abc") });
    w.hold();
    w.failNext();
    const drawn = w.partOf(of("a")).catch((error: unknown) => error);
    const brought = w.partOf(of("a"), bytesOf("abc")).catch((error: unknown) => error);
    w.letGo();
    expect(((await drawn) as Error).message).toBe("the reader fell over");
    expect(await brought).toBe(await drawn);
    expect(w.reads.length).toBe(1);
  });

  it("is each model's own", async () => {
    const w = world({ [fp("a")]: bytesOf("a"), [fp("b")]: bytesOf("bb") });
    expect([(await w.partOf(of("a"))).size[0], (await w.partOf(of("b"))).size[0]]).toEqual([1, 2]);
  });
});

describe("a part kept from one visit to the next", () => {
  /** A cache for the test, which says what was asked of it. */
  function cache(held: Record<string, unknown> = {}) {
    const asked = { gets: [] as string[], puts: [] as string[] };
    const it: PartCache = {
      get: async ({ fingerprint }) => {
        asked.gets.push(fingerprint);
        return held[fingerprint] as ReadPart | undefined;
      },
      put: async ({ fingerprint }, part) => {
        asked.puts.push(fingerprint);
        held[fingerprint] = part;
      },
    };
    return { ...it, asked, held };
  }
  /** Parts over a reader and a store that count, and the cache given. */
  function parts(kept: Record<string, Uint8Array>, c: PartCache) {
    const reads: Uint8Array[] = [];
    const stored: string[] = [];
    const partOf = createParts(
      async (bytes) => {
        reads.push(bytes);
        return partFrom(bytes);
      },
      async (fingerprint) => {
        stored.push(fingerprint);
        return kept[fingerprint];
      },
      c,
    );
    return { partOf, reads, stored };
  }

  it("is taken from there, and neither the model nor the reader is asked for", async () => {
    const before = partFrom(bytesOf("read on an earlier visit"));
    const c = cache({ [fp("a")]: before });
    const w = parts({ [fp("a")]: bytesOf("abc") }, c);
    expect(await w.partOf(of("a"))).toBe(before);
    expect([w.reads.length, w.stored.length, c.asked.puts.length]).toEqual([0, 0, 0]);
    // And once in the visit: the cache is not asked twice.
    await w.partOf(of("a"));
    expect(c.asked.gets).toEqual([fp("a")]);
  });

  it("is put there when it is read, from the store or from the file in hand", async () => {
    const c = cache();
    const w = parts({ [fp("a")]: bytesOf("abc") }, c);
    const a = await w.partOf(of("a"));
    const b = await w.partOf(of("b"), bytesOf("abcd"));
    await Promise.resolve();
    expect(c.asked.puts).toEqual([fp("a"), fp("b")]);
    expect([c.held[fp("a")], c.held[fp("b")]]).toEqual([a, b]);
  });

  it("is not put there when the model is missing or the reading failed", async () => {
    const c = cache();
    const w = parts({}, c);
    await expect(w.partOf(of("a"))).rejects.toBeInstanceOf(MissingModel);
    expect(c.asked.puts).toEqual([]);
  });

  it("is read anew when what is kept is no part, as when another version of the app kept it", async () => {
    for (const stale of [{}, { triangles: [0, 0, 0], size: [1, 1, 1], bodies: 1, kinds: {} }, { triangles: new Float32Array(8), size: [1, 1, 1], bodies: 1, kinds: {} }, { triangles: new Float32Array(9), size: [1, NaN, 1], bodies: 1, kinds: {} }, "a part", null]) {
      const c = cache({ [fp("a")]: stale });
      const w = parts({ [fp("a")]: bytesOf("abc") }, c);
      expect((await w.partOf(of("a"))).size[0], JSON.stringify(stale)).toBe(3);
      expect(w.reads.length).toBe(1);
      expect(isPart(stale)).toBe(false);
    }
    expect(isPart(partFrom(bytesOf("abc")))).toBe(true);
  });

  it("is read all the same when the cache fails, to get or to put", async () => {
    const broken: PartCache = { get: () => Promise.reject(new Error("no storage")), put: () => Promise.reject(new Error("no room")) };
    const w = parts({ [fp("a")]: bytesOf("abc") }, broken);
    expect((await w.partOf(of("a"))).size[0]).toBe(3);
    expect(w.reads.length).toBe(1);
  });
});

/** Parts whose reads wait to be answered, with what each read was given to watch it by. */
function waitingWorld() {
  const reads: { watch: ReadWatch; answer: () => void }[] = [];
  const partOf = createParts(
    (bytes, _scale, watch) =>
      new Promise((resolve, reject) => {
        watch!.signal!.addEventListener("abort", () => reject(new Cancelled()));
        reads.push({ watch: watch!, answer: () => resolve(partFrom(bytes)) });
      }),
    async () => undefined,
  );
  return { partOf, reads };
}

describe("a part's reading that is watched", () => {
  it("that is called off fails as cancelled, and the same file brought again is read again", async () => {
    const { partOf, reads } = waitingWorld();
    const stop = new AbortController();
    const first = partOf(of("a"), bytesOf("abc"), { signal: stop.signal });
    stop.abort();
    await expect(first).rejects.toBeInstanceOf(Cancelled);
    expect(reads[0].watch.signal!.aborted).toBe(true);
    const again = partOf(of("a"), bytesOf("abc"));
    expect(reads.length).toBe(2);
    reads[1].answer();
    expect((await again).size[0]).toBe(3);
  });

  it("goes on for who else asked, and tells each of them how far it is", async () => {
    const { partOf, reads } = waitingWorld();
    const stop = new AbortController();
    const told: number[] = [];
    const late: number[] = [];
    const first = partOf(of("a"), bytesOf("abc"), { signal: stop.signal, onProgress: (p) => told.push(p.done) });
    reads[0].watch.onProgress!({ done: 1, total: 4 });
    const second = partOf(of("a"), bytesOf("abc"), { onProgress: (p) => late.push(p.done) });
    stop.abort();
    await expect(first).rejects.toBeInstanceOf(Cancelled);
    expect(reads[0].watch.signal!.aborted).toBe(false);
    reads[0].watch.onProgress!({ done: 2, total: 4 });
    reads[0].answer();
    expect((await second).size[0]).toBe(3);
    expect(reads.length).toBe(1);
    expect(told).toEqual([1]);
    expect(late).toEqual([1, 2]);
  });

  it("ends when all who asked have called it off", async () => {
    const { partOf, reads } = waitingWorld();
    const [a, b] = [new AbortController(), new AbortController()];
    const first = partOf(of("a"), bytesOf("abc"), { signal: a.signal });
    const second = partOf(of("a"), bytesOf("abc"), { signal: b.signal });
    a.abort();
    expect(reads[0].watch.signal!.aborted).toBe(false);
    b.abort();
    await expect(first).rejects.toBeInstanceOf(Cancelled);
    await expect(second).rejects.toBeInstanceOf(Cancelled);
    expect(reads[0].watch.signal!.aborted).toBe(true);
  });

  it("is not called off by one who calls off a part that is read already", async () => {
    const { partOf, reads } = waitingWorld();
    const first = partOf(of("a"), bytesOf("abc"));
    reads[0].answer();
    await first;
    const stop = new AbortController();
    expect((await partOf(of("a"), bytesOf("abc"), { signal: stop.signal })).size[0]).toBe(3);
    stop.abort();
    expect((await partOf(of("a"))).size[0]).toBe(3);
    expect(reads.length).toBe(1);
  });

  it("is not begun when it was called off while the store was looked into", async () => {
    let answered = 0;
    let letGo = () => {};
    const partOf = createParts(
      async (bytes) => (answered++, partFrom(bytes)),
      () => new Promise<Uint8Array>((go) => (letGo = () => go(bytesOf("abc")))),
    );
    const stop = new AbortController();
    const reading = partOf(of("a"), undefined, { signal: stop.signal });
    stop.abort();
    letGo();
    await expect(reading).rejects.toBeInstanceOf(Cancelled);
    await Promise.resolve();
    expect(answered).toBe(0);
  });
});

describe("whether a part is read already", () => {
  it("is so once its read has given it, and not for another size or a read that failed", async () => {
    const w = world({ [fp("a")]: bytesOf("abc"), [fp("b")]: bytesOf("b") });
    expect(w.partOf.had(of("a"))).toBe(false);
    const going = w.partOf(of("a"));
    expect(w.partOf.had(of("a"))).toBe(false);
    await going;
    expect(w.partOf.had(of("a"))).toBe(true);
    expect(w.partOf.had(of("a", 2))).toBe(false);
    w.failNext();
    await w.partOf(of("b")).catch(() => undefined);
    expect(w.partOf.had(of("b"))).toBe(false);
  });
});
