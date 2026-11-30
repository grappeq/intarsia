import { describe, expect, it } from "vitest";
import type { Design, PlacedModel } from "../core/types";
import { atCorner, boxPath, outlineKey, outlinePath, partsAsShapes, type Outline } from "./outline";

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

describe("a drawing with its parts made into shapes, for its picture", () => {
  const design = (extra: Partial<Design> = {}): Design => ({ sourceName: "", width: 200, height: 100, scale: 1, mirror: false, regions: [{ id: 4, outer: [[0, 0], [10, 0], [10, 10]], holes: [] }], ...extra });
  const plate: Outline = { outer: [[0, 0], [40, 0], [40, 20], [0, 20]], holes: [[[10, 5], [10, 15], [20, 15], [20, 5]]] };
  const known = (m: PlacedModel) => (m.fingerprint === "a".repeat(64) ? [plate] : undefined);

  it("has each part whose outline is known as a shape where the part lies, with the ways through it, and no longer as a model", () => {
    const made = partsAsShapes(design({ models: [model()] }), known);
    expect("models" in made).toBe(false);
    expect(made.regions.length).toBe(2);
    const shape = made.regions[1];
    // The part lies at (20, 30).
    expect(shape.outer).toEqual([[20, 30], [60, 30], [60, 50], [20, 50]]);
    expect(shape.holes).toEqual([[[30, 35], [30, 45], [40, 45], [40, 35]]]);
    // Its number is no shape's of the drawing, and its layer none of the drawing's, which could be hidden.
    expect(shape.id).toBe(5);
    expect(partsAsShapes(design({ models: [model()], layers: [{ id: 0, name: "Hidden", hidden: true }, { id: 3, name: "Other" }] }), known).regions[1].layer).toBe(4);
  });

  it("leaves a part whose outline is not known as a model, to be drawn as its box", () => {
    const unknown = model({ id: 2, fingerprint: "b".repeat(64) });
    const made = partsAsShapes(design({ models: [model(), unknown] }), known);
    expect(made.models).toEqual([unknown]);
    expect(made.regions.length).toBe(2);
    const none = design({ models: [unknown] });
    expect(partsAsShapes(none, known)).toBe(none);
    const bare = design();
    expect(partsAsShapes(bare, known)).toBe(bare);
  });

  it("leaves a part whose outline came to nothing as a model: its box is drawn, and it is not left out", () => {
    const empty = model();
    const made = partsAsShapes(design({ models: [empty] }), () => []);
    expect(made.models).toEqual([empty]);
    expect(made.regions.length).toBe(1);
  });

  it("puts the part where it lies in the stock, whatever an old drawing's scale and mirror", () => {
    // A page of 100 by 50 doubled and mirrored: the stock is 200 by 100. A shape at x in the stock is at 100 - x / 2 on the page.
    const made = partsAsShapes(design({ width: 100, height: 50, scale: 2, mirror: true, models: [model()] }), known);
    expect(made.regions[1].outer).toEqual([[90, 15], [70, 15], [70, 25], [90, 25]]);
  });

  it("does not change the drawing it is made from", () => {
    const from = design({ models: [model()] });
    partsAsShapes(from, known);
    expect(from.regions.length).toBe(1);
    expect(from.models?.length).toBe(1);
  });
});

describe("a part with its shapes, in a picture of the drawing", () => {
  const ring: [number, number][] = [[20, 30], [60, 30], [60, 50], [20, 50]];
  const design = (extra: Partial<Design> = {}): Design => ({ sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [{ id: 0, outer: [[0, 0], [5, 0], [5, 5], [0, 5]], holes: [] }], ...extra });
  const known = () => [{ outer: ring, holes: [] }];

  it("is drawn by its shapes, its outline among them, and not once more by its outline", () => {
    const outline = { id: 1, layer: 1, outer: ring, holes: [], feature: { model: 1, key: "outline@0", kind: "outline" as const, floor: 0 } };
    const made = partsAsShapes(design({ regions: [design().regions[0], outline], models: [model()] }), known);
    expect(made.regions).toEqual([design().regions[0], outline]);
    expect("models" in made).toBe(false);
  });

  it("is drawn by its outline when it has no shapes, and another part with shapes beside it by those", () => {
    const outline = { id: 1, layer: 1, outer: ring, holes: [], feature: { model: 2, key: "outline@0", kind: "outline" as const, floor: 0 } };
    const made = partsAsShapes(design({ regions: [design().regions[0], outline], models: [model(), model({ id: 2 })] }), known);
    expect(made.regions.length).toBe(3);
    expect(made.regions[2].feature).toBeUndefined();
    expect("models" in made).toBe(false);
  });
});
