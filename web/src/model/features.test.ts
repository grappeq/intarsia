import { describe, expect, it } from "vitest";
import type { Design, Feature, FoundShape, PlacedModel, Project, Ring } from "../core/types";
import { carried, carrying, countedIds, countedShapes, shapeCountOf, featureWords, isPlainEdge, shapeLabel, isModelShape, movedFound, partLayer, replaceWords, shapesLost, shapesOf, withFeatures, withoutFeatures } from "./features";
import { modelBox } from "../state/arrange";
import { writtenNotice } from "./rewrite";
import { liftedTo, movedBy, removeModel, stoodOn, turnedTo, withModel, withoutModel } from "./place";

const FP = "a".repeat(64);
const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const hole = (x0: number, y0: number, x1: number, y1: number): Ring => [...square(x0, y0, x1, y1)].reverse();

/** A part 80 by 60 by 12, its box from (20, 30) to (100, 90), the middle at (60, 60). */
const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12], ...extra });
const feature = (key: string, extra: Partial<Feature> = {}): Feature => ({ model: 1, key, kind: "area", floor: 7, ...extra });

/**
 * What the core finds of the part as `part()` places it, largest first: the top area open 6 mm into the waste, the outline, a pocket
 * at 7 with a round hole right through it.
 */
const found = (): FoundShape[] => [
  { outer: square(14, 24, 106, 96), holes: [], feature: feature("area@top", { floor: 12, open: 6 }) },
  { outer: square(20, 30, 100, 90), holes: [], feature: feature("outline@0", { kind: "outline", floor: 0 }) },
  { outer: square(40, 40, 60, 50), holes: [], feature: feature("area@pocket", { top: 12 }) },
  { outer: square(48, 43, 52, 47), holes: [], feature: feature("area@hole", { floor: 0, top: 7, hole: { diameter: 4, end: "through" } }) },
];

/** A stock 200 by 150 with a plate drawn on it (0) and a disc in the plate (1), and the part placed. */
function drawing(extra: Partial<Design> = {}): Design {
  return {
    sourceName: "plate.svg",
    width: 200,
    height: 150,
    scale: 1,
    mirror: false,
    regions: [
      { id: 0, outer: square(120, 10, 190, 60), holes: [hole(140, 20, 160, 40)] },
      { id: 1, outer: square(140, 20, 160, 40), holes: [] },
    ],
    models: [part()],
    ...extra,
  };
}
const steps = (...used: number[][]) => used.map((regionIds, i) => ({ id: `s${i}`, name: `Step ${i + 1}`, regionIds }));
const keys = (design: Design) => shapesOf(design, 1).map((r) => [r.id, r.feature!.key]);
const flat = (ring: Ring) => ring.flat();

describe("a part's shapes written into the drawing", () => {
  it("come on a locked layer of the part's own, named after it, under the drawing's one layer, which is then named", () => {
    const design = withFeatures(drawing(), 1, found(), []);
    expect(design.layers).toEqual([
      { id: 0, name: "Layer 1" },
      { id: 1, name: "bracket.step", locked: true, model: 1 },
    ]);
    expect(shapesOf(design, 1).every((r) => r.layer === 1 && isModelShape(r))).toBe(true);
    expect(partLayer(design, 1)?.id).toBe(1);
  });

  it("get ids above the largest in the drawing, in the order found, largest first, and leave the drawn shapes as they were", () => {
    const before = drawing();
    const design = withFeatures(before, 1, found(), []);
    expect(keys(design)).toEqual([
      [2, "area@top"],
      [3, "outline@0"],
      [4, "area@pocket"],
      [5, "area@hole"],
    ]);
    expect(design.regions.slice(0, 2)).toEqual(before.regions);
    expect(design.regions[0]).toBe(before.regions[0]);
  });

  it("make the layer once: written again, the shapes stay on it and keep their ids by their keys", () => {
    const once = withFeatures(drawing(), 1, found(), []);
    // Found again in another order, with the pocket gone and a new recess.
    const again = found();
    const recess: FoundShape = { outer: square(70, 60, 90, 80), holes: [], feature: feature("area@recess", { floor: 9, top: 12 }) };
    const twice = withFeatures(once, 1, [again[3], recess, again[1], again[0]], []);
    expect(twice.layers?.filter((l) => l.model === 1).length).toBe(1);
    expect(keys(twice)).toEqual([
      [5, "area@hole"],
      [6, "area@recess"],
      [3, "outline@0"],
      [2, "area@top"],
    ]);
  });

  it("keep a shape a step uses that is not found again, marked lost, and drop one no step uses", () => {
    const once = withFeatures(drawing(), 1, found(), []);
    const without = found().filter((shape) => shape.feature.key !== "area@pocket" && shape.feature.key !== "area@hole");
    const twice = withFeatures(once, 1, without, steps([4, 0]));
    expect(keys(twice)).toEqual([
      [2, "area@top"],
      [3, "outline@0"],
      [4, "area@pocket"],
    ]);
    expect(shapesOf(twice, 1).find((r) => r.id === 4)?.feature?.lost).toBe(true);
    // Found once more, it is no longer lost, and keeps its id.
    const thrice = withFeatures(twice, 1, found(), steps([4, 0]));
    expect(shapesOf(thrice, 1).find((r) => r.id === 4)?.feature?.lost).toBeUndefined();
    // The hole, dropped when it was not found, comes back as a shape of its own, with an id above the largest there is.
    expect(keys(thrice).map(([id]) => id)).toEqual([2, 3, 4, 5]);
  });

  it("leave another part's shapes and layer as they are", () => {
    const two = drawing({ models: [part(), part({ id: 2, at: [120, 80], name: "lid.step" })] });
    const lid = found().map((shape) => ({ ...shape, feature: { ...shape.feature, model: 2 } }));
    const both = withFeatures(withFeatures(two, 2, lid, []), 1, found(), []);
    const again = withFeatures(both, 1, found().slice(0, 2), []);
    expect(shapesOf(again, 2)).toEqual(shapesOf(both, 2));
    expect(again.layers?.map((l) => l.name)).toEqual(["Layer 1", "lid.step", "bracket.step"]);
  });

  it("are named after the part with a number when a layer has its name", () => {
    const design = withFeatures(drawing({ layers: [{ id: 0, name: "bracket.step" }] }), 1, found(), []);
    expect(design.layers?.[1]).toEqual({ id: 1, name: "bracket.step 2", locked: true, model: 1 });
  });

  it("are none for a part that is not in the drawing", () => {
    const design = drawing();
    expect(withFeatures(design, 7, found(), [])).toBe(design);
  });
});

describe("a part's shapes carried with it", () => {
  const written = () => withFeatures(drawing(), 1, found(), []);
  const shape = (design: Design, key: string) => shapesOf(design, 1).find((r) => r.feature?.key === key)!;
  const close = (a: Ring, b: Ring, digits: number) => flat(a).forEach((v, i) => expect(v).toBeCloseTo(flat(b)[i], digits));

  it("move with it when it is moved, and the drawn shapes stay", () => {
    const before = written();
    const after = withModel(before, 1, (m) => movedBy(m, 5, -10));
    expect(after.models?.[0].at).toEqual([25, 20]);
    expect(shape(after, "area@pocket").outer).toEqual(square(45, 30, 65, 40));
    expect(shape(after, "outline@0").outer).toEqual(square(25, 20, 105, 80));
    expect(shape(after, "area@pocket").feature).toEqual(shape(before, "area@pocket").feature);
    expect(after.regions.slice(0, 2)).toEqual(before.regions.slice(0, 2));
  });

  it("carry the areas the outline keeps: moved, turned and lifted with it", () => {
    const kept: FoundShape[] = [
      {
        outer: square(20, 30, 100, 90),
        holes: [],
        feature: feature("outline@0", { kind: "outline", floor: 0, areas: [{ outer: square(20, 30, 100, 90), floor: 12, open: true }, { outer: square(40, 40, 60, 50), holes: [hole(48, 43, 52, 47)], top: 12, floor: 7 }] }),
      },
    ];
    const before = withFeatures(drawing(), 1, kept, []);
    const moved = withModel(before, 1, (m) => movedBy(m, 5, -10));
    const areas = (design: Design) => shape(design, "outline@0").feature!.areas!;
    expect(areas(moved)[1]).toEqual({ outer: square(45, 30, 65, 40), holes: [hole(53, 33, 57, 37)], top: 12, floor: 7 });
    expect(areas(moved)[0]).toEqual({ outer: square(25, 20, 105, 80), floor: 12, open: true });
    const turned = withModel(before, 1, (m) => turnedTo(m, 90));
    expect(areas(turned)[1].outer).toEqual([
      [80, 40],
      [80, 60],
      [70, 60],
      [70, 40],
    ]);
    const lifted = withModel(before, 1, (m) => liftedTo(m, 2));
    expect(areas(lifted)[1]).toMatchObject({ outer: square(40, 40, 60, 50), top: 14, floor: 9 });
    expect(areas(lifted)[0]).toMatchObject({ floor: 14, open: true });
    expect(areas(lifted)[0].top).toBeUndefined();
  });

  it("turn with it about the middle of its box, a quarter turn exactly", () => {
    const after = withModel(written(), 1, (m) => turnedTo(m, 90));
    // The box, 60 by 80 now, keeps its middle at (60, 60); (x, y) goes to (120 - y, x).
    expect(after.models?.[0].at).toEqual([30, 20]);
    expect(shape(after, "area@pocket").outer).toEqual([
      [80, 40],
      [80, 60],
      [70, 60],
      [70, 40],
    ]);
    expect(shape(after, "outline@0").outer).toEqual([
      [90, 20],
      [90, 100],
      [30, 100],
      [30, 20],
    ]);
  });

  it("turn with it by 37 degrees, as worked out by hand", () => {
    const after = withModel(written(), 1, (m) => turnedTo(m, 37));
    // cos 37° = 0.79864, sin 37° = 0.60182, about (60, 60): (40, 40) goes to (56.06359, 31.99099), (60, 40) to (72.03630, 44.02729).
    expect(after.models?.[0].at).toEqual([10.000129, 11.968334]);
    close(shape(after, "area@pocket").outer.slice(0, 1), [[56.06359026, 31.99098934]], 5);
    close(shape(after, "area@pocket").outer.slice(1, 2), [[72.03630046, 44.02728980]], 5);
    // The outline's corner that was lowest is the lowest of the box round the part turned.
    close(shape(after, "outline@0").outer.slice(0, 1), [[46.10903029, 11.96833377]], 5);
  });

  it("rise with it when it is lifted: its heights, not its outlines", () => {
    const before = written();
    const after = withModel(before, 1, (m) => liftedTo(m, 3));
    expect(shape(after, "area@pocket").outer).toEqual(shape(before, "area@pocket").outer);
    expect(shape(after, "area@pocket").feature).toMatchObject({ floor: 10, top: 15 });
    expect(shape(after, "area@hole").feature).toMatchObject({ floor: 3, top: 10 });
    expect(shape(after, "area@top").feature?.top).toBeUndefined();
    const tipped = withFeatures(drawing(), 1, [{ outer: square(48, 43, 52, 47), holes: [], feature: feature("hole@tip", { kind: "hole", floor: 4, hole: { diameter: 4, end: "point", angle: 118, tip: 2.8 } }) }], []);
    expect(shape(withModel(tipped, 1, (m) => liftedTo(m, 3)), "hole@tip").feature?.hole?.tip).toBeCloseTo(5.8, 12);
  });

  it("come back where they were after four quarter turns, within 1e-9", () => {
    const start = written();
    let design = start;
    for (const turn of [90, 180, 270, 360]) design = withModel(design, 1, (m) => turnedTo(m, turn));
    expect(design.models).toEqual(start.models);
    shapesOf(design, 1).forEach((region, i) => {
      const was = shapesOf(start, 1)[i];
      flat(region.outer).forEach((v, k) => expect(Math.abs(v - flat(was.outer)[k])).toBeLessThan(1e-9));
    });
  });

  it("are not carried to another side up or another body: those are other shapes, written anew, and moving the part that way is refused", () => {
    const before = written();
    expect(() => withModel(before, 1, (m) => stoodOn(m, "-z"))).toThrow("withModel moves, turns and lifts a part");
    expect(() => withModel(before, 1, (m) => ({ ...m, body: 0 }))).toThrow("withModel moves, turns and lifts a part");
    expect(() => withModel(before, 1, (m) => ({ ...m, name: "other.step" }))).toThrow("withModel moves, turns and lifts a part");
    expect(carried(before, part(), part({ body: 0, at: [0, 0] }))).toBe(before);
  });

  it("turn the short way across half a turn: from 170 to -170 degrees is 20 degrees on", () => {
    const before = turnedTo(part(), 170);
    const after = turnedTo(before, -170);
    expect(after.turn).toBe(-170);
    const middle = (m: PlacedModel) => {
      const [x0, y0, x1, y1] = modelBox(m);
      return [(x0 + x1) / 2, (y0 + y1) / 2];
    };
    const [a, b] = [middle(before), middle(after)];
    const [cos, sin] = [Math.cos((20 * Math.PI) / 180), Math.sin((20 * Math.PI) / 180)];
    const moved = carrying(before, after)!({ outer: [[40, 40]], holes: [] });
    expect(moved.outer[0][0]).toBeCloseTo(b[0] + (40 - a[0]) * cos - (40 - a[1]) * sin, 9);
    expect(moved.outer[0][1]).toBeCloseTo(b[1] + (40 - a[0]) * sin + (40 - a[1]) * cos, 9);
  });

  it("carry a lost shape too, turned and lifted, and it stays lost", () => {
    const once = withFeatures(drawing(), 1, found(), []);
    const lost = withFeatures(once, 1, found().filter((f) => f.feature.key !== "area@pocket"), steps([4]));
    const after = withModel(withModel(lost, 1, (m) => turnedTo(m, 90)), 1, (m) => liftedTo(m, 2));
    const pocket = shape(after, "area@pocket");
    expect(pocket.feature).toMatchObject({ lost: true, floor: 9, top: 14 });
    expect(pocket.outer).toEqual([
      [80, 40],
      [80, 60],
      [70, 60],
      [70, 40],
    ]);
  });

  it("leave the drawing as it is when nothing moves", () => {
    const before = written();
    expect(carried(before, part(), part())).toBe(before);
    expect(withModel(before, 1, (m) => movedBy(m, 0, 0))).toBe(before);
  });

  it("carry shapes found for one placing to another, and make them the other part's", () => {
    const moved = movedFound(found(), part(), part({ id: 5, at: [30, 30] }));
    expect(moved[2]).toEqual({ outer: square(50, 40, 70, 50), holes: [], feature: feature("area@pocket", { top: 12, model: 5 }) });
  });
});

describe("a part taken away", () => {
  const project = (used: number[][]): Pick<Project, "design" | "steps"> => ({ design: withFeatures(drawing(), 1, found(), []), steps: steps(...used) as Project["steps"] });

  it("takes its shapes and its layer with it, and a drawing left with one layer has none again", () => {
    const design = withoutModel(withFeatures(drawing(), 1, found(), []), 1);
    expect(design.regions.map((r) => r.id)).toEqual([0, 1]);
    expect(design.layers).toBeUndefined();
    expect(design.models).toBeUndefined();
    // With layers of its own, the drawing keeps them.
    const layered = withoutFeatures(withFeatures(drawing({ layers: [{ id: 0, name: "Plate" }, { id: 3, name: "Marks" }] }), 1, found(), []), 1);
    expect(layered.layers?.map((l) => l.name)).toEqual(["Plate", "Marks"]);
  });

  it("takes its shapes out of the steps, and a step left without shapes goes", () => {
    const before = project([[4, 0], [5], [0]]);
    expect(shapesLost(before, 1)).toEqual([
      { id: "s0", name: "Step 1", shapes: [4], emptied: false },
      { id: "s1", name: "Step 2", shapes: [5], emptied: true },
    ]);
    const after = removeModel(before, 1);
    expect(after.steps.map((s) => [s.id, s.regionIds])).toEqual([
      ["s0", [0]],
      ["s2", [0]],
    ]);
    expect(removeModel(after, 1)).toBe(after);
  });
});

describe("a part's shape as the drawing names it", () => {
  it("says which part it is of and how deep it lies below the surface of the stock", () => {
    expect(featureWords(feature("a", { floor: 8 }), "bracket.step", 12)).toBe("on bracket.step, floor 4 mm deep");
    expect(featureWords(feature("a", { floor: 12, open: 6 }), "bracket.step", 12)).toBe("on bracket.step, floor 0 mm deep, open");
    expect(featureWords(feature("a", { floor: 0, hole: { diameter: 6, end: "through" } }), "bracket.step", 12)).toBe("on bracket.step, Ø 6, through");
    expect(featureWords(feature("a", { kind: "outline", floor: 0 }), "bracket.step", 12)).toBe("on bracket.step, outline, through");
    expect(featureWords(feature("a", { kind: "outline", floor: 2 }), "bracket.step", 12)).toBe("on bracket.step, outline, 10 mm deep");
    expect(featureWords(feature("a", { floor: 15, lost: true }), "bracket.step", 12)).toBe("on bracket.step, floor 3 mm above the stock, lost");
  });
});

describe("what is said when shapes come to nothing", () => {
  it("says that the side, the body or the shapes stayed as they were, and why, in a line", () => {
    expect(writtenNotice({ how: "failed", why: "This model is not kept in this browser." }, "bracket.step", "side")).toEqual({ kind: "error", text: "bracket.step: side not changed. This model is not kept in this browser." });
    expect(writtenNotice({ how: "dropped" }, "bracket.step", "body")).toEqual({ kind: "info", text: "bracket.step: body not changed; the part changed meanwhile." });
    expect(writtenNotice({ how: "dropped" }, "bracket.step", "shapes")).toEqual({ kind: "info", text: "bracket.step: shapes not written; the part changed meanwhile." });
    expect(writtenNotice({ how: "written", model: part(), shapes: 2, lost: [] }, "bracket.step", "side")).toBeNull();
  });
});

describe("the question asked before the drawing is replaced", () => {
  it("says that the steps on a part's shapes go too, when there are such", () => {
    const design = withFeatures(drawing(), 1, found(), []);
    expect(replaceWords({ design, steps: steps([4]) as Project["steps"] })).toBe(" Those on the parts' shapes too.");
    expect(replaceWords({ design, steps: steps([0]) as Project["steps"] })).toBe("");
    // A shape of a part that is gone is drawn.
    expect(replaceWords({ design: { ...design, models: [] }, steps: steps([4]) as Project["steps"] })).toBe("");
    // A step that turns a part holds no shape, and goes all the same.
    const lathe = { id: "l", name: "Profile", material: "hardwood", regionIds: [], task: { type: "lathe", model: 1 } };
    expect(replaceWords({ design, steps: [lathe] as unknown as Project["steps"] })).toBe(" Those on the parts too.");
  });
});

describe("a shape's label in the drawing", () => {
  const base = { id: 12, open: false, locked: false, selected: false, thickness: 12 };
  it("names it by its id, as the panel's rows, the files and agents do, with its layer where there are several", () => {
    expect(shapeLabel(base)).toBe("Shape 12");
    expect(shapeLabel({ ...base, open: true, layerName: "Marks", locked: true, inlay: "Walnut", selected: true })).toBe("Line 12, on Marks, locked, in Walnut, selected");
    expect(shapeLabel({ ...base, usedBy: "Pocket 1" })).toBe("Shape 12, used by Pocket 1");
  });

  it("says of a part's shape which part it is of and how deep it lies, in place of its layer", () => {
    expect(shapeLabel({ ...base, feature: feature("a", { floor: 8 }), partName: "bracket.step", layerName: "bracket.step" })).toBe("Shape 12, on bracket.step, floor 4 mm deep");
    expect(shapeLabel({ ...base, feature: feature("a", { floor: 8 }) })).toBe("Shape 12, on a part no longer there, floor 4 mm deep");
  });
});

describe("a part's plain edge", () => {
  const plain = (extra: Partial<Feature> = {}) => feature("p", { kind: "edge", floor: 9, top: 9, edge: { side: "inside", width: 0 }, ...extra });

  it("is an edge of no width, with neither an angle nor a radius", () => {
    expect(isPlainEdge(plain())).toBe(true);
    expect(isPlainEdge(plain({ edge: { side: "outside", width: 0 } }))).toBe(true);
    expect(isPlainEdge(plain({ edge: { side: "inside", width: 1, angle: 45 } }))).toBe(false);
    expect(isPlainEdge(plain({ edge: { side: "inside", width: 0, angle: 45 } }))).toBe(false);
    expect(isPlainEdge(plain({ edge: { side: "inside", width: 0, radius: 2 } }))).toBe(false);
    expect(isPlainEdge(plain({ kind: "hole" }))).toBe(false);
    expect(isPlainEdge(feature("a"))).toBe(false);
    expect([isPlainEdge(undefined), isPlainEdge(null)]).toEqual([false, false]);
  });

  it("is named by its side and how deep its line lies, with no bevel or foot", () => {
    expect(featureWords(plain(), "bracket.step", 12)).toBe("on bracket.step, plain edge, inside, 3 mm down");
    expect(featureWords(plain({ floor: 12, top: 12, edge: { side: "outside", width: 0 } }), "bracket.step", 12)).toBe("on bracket.step, plain edge, outside, at the top");
    expect(featureWords(plain({ floor: 13.5, top: 13.5 }), "bracket.step", 12)).toBe("on bracket.step, plain edge, inside, 1.5 mm above the stock");
    expect(shapeLabel({ id: 17, open: false, locked: false, selected: false, thickness: 12, feature: plain(), partName: "X" })).toBe("Shape 17, on X, plain edge, inside, 3 mm down");
  });

  it("is not counted among the part's shapes in Layers", () => {
    const regions = [
      { id: 1, outer: square(0, 0, 10, 10), holes: [], feature: feature("a") },
      { id: 2, outer: square(2, 2, 4, 4), holes: [], feature: plain() },
      { id: 3, outer: square(5, 5, 6, 6), holes: [], feature: feature("e", { kind: "edge", edge: { side: "inside", width: 1, angle: 45 } }) },
      { id: 4, outer: square(0, 0, 1, 1), holes: [] },
    ];
    expect(countedShapes(regions).map((r) => r.id)).toEqual([1, 3, 4]);
    expect(countedIds({ regions }, [4, 2, 3, 9])).toEqual([4, 3, 9]);
    expect(shapeCountOf({ regions })).toBe(3);
    expect([shapeCountOf(null), shapeCountOf(undefined)]).toEqual([0, 0]);
  });
});

describe("a bevel along part of a rim", () => {
  const along = feature("e", { kind: "edge", floor: 4, edge: { side: "outside", width: 2, angle: 45, along: { from: 0, to: 1.5 } } });

  it("is counted among the part's shapes, as a whole bevel is, and is no plain edge", () => {
    const regions = [
      { id: 1, outer: square(0, 0, 10, 10), holes: [], feature: feature("a") },
      { id: 2, outer: square(0, 0, 10, 10), holes: [], feature: along },
      { id: 3, outer: square(0, 0, 10, 10), holes: [], feature: feature("p", { kind: "edge", edge: { side: "inside", width: 0 } }) },
    ];
    expect(isPlainEdge(along)).toBe(false);
    expect(countedShapes(regions).map((r) => r.id)).toEqual([1, 2]);
    expect(shapeCountOf({ regions })).toBe(2);
  });

  it("says how far it runs in its label", () => {
    expect(featureWords(along, "bracket.step", 12, 15)).toBe("on bracket.step, bevel 2 mm, V-bit 90°, along 15 mm, outside, foot 8 mm deep");
    expect(featureWords(along, "bracket.step", 12)).toBe("on bracket.step, bevel 2 mm, V-bit 90°, outside, foot 8 mm deep");
    expect(shapeLabel({ id: 9, open: false, locked: false, selected: false, thickness: 12, feature: along, partName: "X", alongLength: 15 })).toBe("Shape 9, on X, bevel 2 mm, V-bit 90°, along 15 mm, outside, foot 8 mm deep");
  });
});
