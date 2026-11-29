import { describe, expect, it } from "vitest";
import type { PlacedModel } from "../core/types";
import { atCorner, boxPath, outlineKey, outlinePath } from "./outline";

const model = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "a".repeat(64), name: "part.step", up: "+z", at: [20, 30], size: [40, 20, 6], ...extra });

describe("what a part's outline depends on", () => {
  it("is the model, the body, the side that is up and the turn", () => {
    const key = outlineKey(model());
    expect(outlineKey(model({ up: "-z" }))).not.toBe(key);
    expect(outlineKey(model({ turn: 90 }))).not.toBe(key);
    expect(outlineKey(model({ body: 0 }))).not.toBe(key);
    expect(outlineKey(model({ fingerprint: "b".repeat(64) }))).not.toBe(key);
  });

  it("is not where the part lies, how far it is lifted, its number or its name", () => {
    const key = outlineKey(model());
    expect(outlineKey(model({ at: [0, 99] }))).toBe(key);
    expect(outlineKey(model({ lift: 3 }))).toBe(key);
    expect(outlineKey(model({ id: 7, name: "other.step" }))).toBe(key);
    // No turn and a turn of nothing are the same.
    expect(outlineKey(model({ turn: 0 }))).toBe(key);
  });

  it("is worked out for the part at the stock's corner, on its bottom", () => {
    const corner = atCorner(model({ lift: 3, turn: 30, body: 1 }));
    expect(corner.at).toEqual([0, 0]);
    expect("lift" in corner).toBe(false);
    expect([corner.turn, corner.body, corner.up, corner.fingerprint]).toEqual([30, 1, "+z", "a".repeat(64)]);
  });
});

describe("an outline as a path of the drawing", () => {
  const square = { outer: [[0, 0], [10, 0], [10, 10], [0, 10]] as [number, number][], holes: [[[4, 4], [4, 6], [6, 6], [6, 4]] as [number, number][]] };

  it("is moved to where the part lies, with Y turned down", () => {
    // A stock 100 high: a point 30 up from its bottom is 70 down from its top.
    expect(outlinePath([square], [20, 30], 100)).toBe("M20.000 70.000L30.000 70.000L30.000 60.000L20.000 60.000Z" + "M24.000 66.000L24.000 64.000L26.000 64.000L26.000 66.000Z");
  });

  it("has every piece and every way through in it, each closed", () => {
    const path = outlinePath([square, { outer: [[50, 0], [60, 0], [55, 8]], holes: [] }], [0, 0], 100);
    expect(path.match(/M/g)?.length).toBe(3);
    expect(path.match(/Z/g)?.length).toBe(3);
    expect(outlinePath([], [0, 0], 100)).toBe("");
  });

  it("is the box round a part when that is all there is to draw", () => {
    expect(boxPath([20, 30, 60, 50], 100)).toBe("M20.000 70.000L60.000 70.000L60.000 50.000L20.000 50.000Z");
  });
});
