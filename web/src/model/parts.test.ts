import { describe, expect, it } from "vitest";
import { createParts, MissingModel } from "./parts";
import type { ReadPart } from "./reader";

const fp = (digit: string) => digit.repeat(64);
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
    const first = w.partOf(fp("a"), bytesOf("abc"));
    const second = w.partOf(fp("a"), bytesOf("abc"));
    expect((await first).size[0]).toBe(3);
    expect(await second).toBe(await first);
    expect(await w.partOf(fp("a"))).toBe(await first);
    expect(w.reads.length).toBe(1);
  });

  it("is read from the store when no bytes are given", async () => {
    const w = world({ [fp("a")]: bytesOf("kept!") });
    expect((await w.partOf(fp("a"))).size[0]).toBe(5);
    expect(w.reads.length).toBe(1);
  });

  it("is missing when the store has no such model, and is looked for again when next asked for", async () => {
    const w = world();
    const failed = await w.partOf(fp("a")).catch((error: unknown) => error);
    expect(failed).toBeInstanceOf(MissingModel);
    expect((failed as MissingModel).fingerprint).toBe(fp("a"));
    expect(w.reads.length).toBe(0);
    // The model has been brought since.
    w.kept[fp("a")] = bytesOf("abc");
    expect((await w.partOf(fp("a"))).size[0]).toBe(3);
  });

  it("is read again after a reading that failed", async () => {
    const w = world({ [fp("a")]: bytesOf("abc") });
    w.failNext();
    await expect(w.partOf(fp("a"))).rejects.toThrow("the reader fell over");
    expect((await w.partOf(fp("a"))).size[0]).toBe(3);
    expect(w.reads.length).toBe(2);
  });

  it("is read from the file in hand when it was asked for a moment before without it, and the store has none", async () => {
    const w = world();
    w.hold();
    // The drawing asks for a part that is placed; its file is dropped before the store has answered.
    const drawn = w.partOf(fp("a")).catch((error: unknown) => error);
    const brought = w.partOf(fp("a"), bytesOf("abcd"));
    const again = w.partOf(fp("a"), bytesOf("abcd"));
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
    const drawn = w.partOf(fp("a")).catch((error: unknown) => error);
    const brought = w.partOf(fp("a"), bytesOf("abc")).catch((error: unknown) => error);
    w.letGo();
    expect(((await drawn) as Error).message).toBe("the reader fell over");
    expect(await brought).toBe(await drawn);
    expect(w.reads.length).toBe(1);
  });

  it("is each model's own", async () => {
    const w = world({ [fp("a")]: bytesOf("a"), [fp("b")]: bytesOf("bb") });
    expect([(await w.partOf(fp("a"))).size[0], (await w.partOf(fp("b"))).size[0]]).toEqual([1, 2]);
  });
});
