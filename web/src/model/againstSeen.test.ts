import { describe, expect, it } from "vitest";
import { againstAt, hasAgainst } from "./againstSeen";

const some = Float32Array.from([0.1, NaN]);
const kinds = Uint8Array.from([1, 0]);

describe("whether the stock was held against a part", () => {
  it("is so where some point of the list has a difference", () => {
    expect(hasAgainst({ snapshots: [{}, { against: some }] })).toBe(true);
  });

  it("is not for no list, no snapshots, snapshots without one, or empty ones, even where a part is said to be checked", () => {
    expect(hasAgainst(null)).toBe(false);
    expect(hasAgainst(undefined)).toBe(false);
    expect(hasAgainst({})).toBe(false);
    expect(hasAgainst({ snapshots: [] })).toBe(false);
    expect(hasAgainst({ snapshots: [{}, { against: new Float32Array(0) }] })).toBe(false);
    expect(hasAgainst({ models: [{ unchecked: null }], snapshots: [{}, {}] } as never)).toBe(false);
  });
});

describe("the difference at the point of the list shown", () => {
  const result = { snapshots: [{}, { against: some, againstKinds: kinds }, { against: some }, { against: new Float32Array(0), againstKinds: kinds }] };

  it("is that snapshot's arrays", () => {
    expect(againstAt(result, 1)).toEqual({ difference: some, kinds });
    expect(againstAt(result, 1)!.difference).toBe(some);
  });

  it("has no bytes where the snapshot has none", () => {
    expect(againstAt(result, 2)).toEqual({ difference: some, kinds: undefined });
  });

  it("is none for the fresh stock without one, an empty array, a point past the list, and a list without arrays or none", () => {
    expect(againstAt(result, 0)).toBeUndefined();
    expect(againstAt(result, 3)).toBeUndefined();
    expect(againstAt(result, 9)).toBeUndefined();
    expect(againstAt({ snapshots: [{}, {}] }, 0)).toBeUndefined();
    expect(againstAt({}, 0)).toBeUndefined();
    expect(againstAt(null, 0)).toBeUndefined();
  });

  it("is the fresh stock's own where it has one", () => {
    expect(againstAt({ snapshots: [{ against: some }] }, 0)?.difference).toBe(some);
  });
});
