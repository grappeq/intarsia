// What a part is kept under from one visit to the next. A part kept under a
// key that says too little would be taken for one made otherwise.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import pkg from "../../package.json";
import { notesMadeBy, PART_MADE, partKey } from "./live";
import { ANGLE, DEFLECTION } from "./reader";

const fp = (digit: string) => digit.repeat(64);
const of = (digit: string, scale?: number) => ({ fingerprint: fp(digit), scale });

describe("what a read part is kept under", () => {
  it("names the model, the reader and its version, and how finely it was read", () => {
    const key = partKey(of("a"));
    expect(key.startsWith(`${fp("a")}|`)).toBe(true);
    expect(key).toContain(`occt-wasm@${pkg.dependencies["occt-wasm"]}`);
    expect(key.split("|")).toContain(String(DEFLECTION));
    expect(key.split("|")).toContain(String(ANGLE));
  });

  it("is another for another model, and for another version of the reader", () => {
    expect(partKey(of("b"))).not.toBe(partKey(of("a")));
    expect(partKey(of("a"), "9.9.9")).not.toBe(partKey(of("a")));
    expect(partKey(of("a"), pkg.dependencies["occt-wasm"])).toBe(partKey(of("a")));
  });

  it("is another for the same model at another size, and as it was for one of its file's size", () => {
    const keys = [of("a"), of("a", 1.2), of("a", 1.21), of("a", 0.5)].map((one) => partKey(one));
    expect(new Set(keys).size).toBe(4);
    expect(partKey(of("a", 1))).toBe(partKey(of("a")));
  });

  it("is of one model alone: the store finds a model's parts by the fingerprint the key begins with", () => {
    // No key of one model begins as the key of another does.
    expect(partKey(of("a")).split("|")[0]).toBe(fp("a"));
    expect(partKey(of("a")).split("|").length).toBe(5);
  });
});

describe("what a read part is kept under, now that a dense body is read coarser", () => {
  it("is not what a part kept before was kept under, so that such a part is read once more", () => {
    expect(PART_MADE).toBe(4);
    expect(partKey(of("a")).endsWith("|4")).toBe(true);
    // As it was kept before: the same but for how the app makes a part.
    const before = `${fp("a")}|occt-wasm@${pkg.dependencies["occt-wasm"]}|${DEFLECTION}|${ANGLE}|3`;
    expect(partKey(of("a"))).not.toBe(before);
  });
});

describe("what kept notes follow from", () => {
  it("names the core and the reader, and is nothing where the core is not known", () => {
    expect(notesMadeBy("abc")).toContain("abc");
    expect(notesMadeBy("abc")).not.toBe(notesMadeBy("abd"));
    expect(notesMadeBy("abc", "9.9.9")).not.toBe(notesMadeBy("abc"));
    expect(notesMadeBy("")).toBe("");
  });
});
