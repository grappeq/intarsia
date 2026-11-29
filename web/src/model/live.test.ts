// What a part is kept under from one visit to the next. A part kept under a
// key that says too little would be taken for one made otherwise.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import pkg from "../../package.json";
import { partKey } from "./live";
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
