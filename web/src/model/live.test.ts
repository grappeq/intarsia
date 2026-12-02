// What a part is kept under from one visit to the next. A part kept under a
// key that says too little would be taken for one made otherwise.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import pkg from "../../package.json";
import { PART_MADE, partKey } from "./live";
import { ANGLE, DEFLECTION } from "./reader";

const fp = (digit: string) => digit.repeat(64);

describe("what a read part is kept under", () => {
  it("names the model, the reader and its version, and how finely it was read", () => {
    const key = partKey(fp("a"));
    expect(key.startsWith(`${fp("a")}|`)).toBe(true);
    expect(key).toContain(`occt-wasm@${pkg.dependencies["occt-wasm"]}`);
    expect(key.split("|")).toContain(String(DEFLECTION));
    expect(key.split("|")).toContain(String(ANGLE));
  });

  it("is another for another model, and for another version of the reader", () => {
    expect(partKey(fp("b"))).not.toBe(partKey(fp("a")));
    expect(partKey(fp("a"), "9.9.9")).not.toBe(partKey(fp("a")));
    expect(partKey(fp("a"), pkg.dependencies["occt-wasm"])).toBe(partKey(fp("a")));
  });

  it("is of one model alone: the store finds a model's parts by the fingerprint the key begins with", () => {
    // No key of one model begins as the key of another does.
    expect(partKey(fp("a")).split("|")[0]).toBe(fp("a"));
    expect(partKey(fp("a")).split("|").length).toBe(5);
  });
});

describe("what a read part is kept under, now that it has faces", () => {
  it("is not what a part kept before faces was kept under, so that such a part is read once more", () => {
    expect(PART_MADE).toBe(3);
    expect(partKey(fp("a")).endsWith("|3")).toBe(true);
    // As it was kept before: the same but for how the app makes a part.
    const before = `${fp("a")}|occt-wasm@${pkg.dependencies["occt-wasm"]}|${DEFLECTION}|${ANGLE}|2`;
    expect(partKey(fp("a"))).not.toBe(before);
  });
});
