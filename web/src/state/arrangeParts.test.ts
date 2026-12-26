// A selection in Edit that holds parts beside drawn shapes: its box, moving it, the parts' height in the stock, centring, aligning,
// and what of the bar a part greys.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import { defaultInlay } from "./model";
import type { Design, DesignRegion, PlacedModel, Project, Ring } from "../core/types";
import { moveOnBoard, placedBox, centreOnBoard, duplicateShapes, rotateOnBoard, removeShapes } from "./arrange";
import { MOST_AWAY, removeModel } from "../model/place";
import { initial, reducer, type AppState } from "./store";
import {
  ALREADY,
  NOTHING_LEFT,
  NO_SHAPES_LEFT,
  alignHolds,
  centreInHeight,
  tallerThanMaterial,
  greyedName,
  partFileGreyed,
  deleteRefused,
  planDelete,
  copySelection,
  deleteQuestion,
  deleteSelection,
  partBox,
  turnSelection,
  KEEP_ONLY_DRAWN,
  NOT_MIRRORED,
  SCALE_ONE_PART,
  LAYER_DRAWN,
  NO_PART,
  NOT_READ,
  NOT_WITH_DRAWN,
  ONE_PART,
  WRITING,
  centreSelection,
  flushWithTop,
  moveSelection,
  partCaption,
  partGreyed,
  partOfShape,
  partPickable,
  partSize,
  partsInBox,
  partsKept,
  selectionBox,
  selectionTall,
  selectionWords,
  selectionZ,
  sitOnBottom,
  splitShapes,
  withSelectionZ,
} from "./arrangeParts";

const FP = "a".repeat(64);
const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const drawn = (id: number, ring: Ring, layer = 0): DesignRegion => ({ id, outer: ring, holes: [], ...(layer ? { layer } : {}) });
const partShape = (id: number, model: number, ring: Ring, layer: number): DesignRegion => ({ id, layer, outer: ring, holes: [], feature: { model, key: `k${id}`, kind: "area", floor: 2 } });
const bracket: PlacedModel = { id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [40, 20, 6] };
const plate: PlacedModel = { id: 2, fingerprint: FP, name: "plate.step", up: "+z", at: [100, 10], size: [30, 30, 4], lift: 2 };

/** A stock 200 by 100, a drawn square (1), the bracket with two shapes (2, 3) on its layer (1), and the plate without shapes. */
function design(extra: Partial<Design> = {}): Design {
  return {
    sourceName: "test.svg",
    width: 200,
    height: 100,
    scale: 1,
    mirror: false,
    layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
    regions: [drawn(1, square(0, 0, 10, 10)), partShape(2, 1, square(20, 30, 60, 50), 1), partShape(3, 1, square(25, 35, 30, 40), 1)],
    models: [bracket, plate],
    ...extra,
  };
}
const model = (d: Design, id: number) => d.models!.find((m) => m.id === id)!;
const region = (d: Design, id: number) => d.regions.find((r) => r.id === id)!;

describe("what can be selected of the parts", () => {
  it("is a part in the drawing whose layer is not hidden", () => {
    expect(partPickable(design(), 1)).toBe(true);
    // The plate has no shapes and no layer: it is taken by its outline and its name.
    expect(partPickable(design(), 2)).toBe(true);
    expect(partPickable(design(), 9)).toBe(false);
    const hidden = design({ layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, hidden: true, model: 1 }] });
    expect(partPickable(hidden, 1)).toBe(false);
    expect(partsKept(hidden, [1, 2, 2, 9])).toEqual([2]);
    expect(partsKept(null, [1])).toEqual([]);
  });

  it("tells a part's shapes from drawn ones: a part's shape stands for its part", () => {
    expect(splitShapes(design(), [1, 2, 3, 7])).toEqual({ shapes: [1, 7], parts: [1] });
    expect(partOfShape(design(), 3)).toBe(1);
    expect(partOfShape(design(), 1)).toBeNull();
    // A shape whose part is gone is taken as drawn.
    const gone = design({ models: [plate] });
    expect(splitShapes(gone, [2])).toEqual({ shapes: [2], parts: [] });
    expect(partOfShape(gone, 2)).toBeNull();
  });

  it("takes a part into a dragged box only when its whole box lies inside", () => {
    expect(partsInBox(design(), [0, 0, 200, 100])).toEqual([1, 2]);
    expect(partsInBox(design(), [19, 29, 61, 51])).toEqual([1]);
    expect(partsInBox(design(), [21, 29, 61, 51])).toEqual([]);
    const hidden = design({ layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, hidden: true, model: 1 }] });
    expect(partsInBox(hidden, [0, 0, 200, 100])).toEqual([2]);
  });
});

describe("the box round a selection", () => {
  it("is a drawn shape's box, a part's box, or the box round both, in the stock's millimetres", () => {
    expect(selectionBox(design(), [1], [])).toEqual({ x: 0, y: 0, width: 10, height: 10 });
    expect(selectionBox(design(), [], [1])).toEqual({ x: 20, y: 30, width: 40, height: 20 });
    expect(selectionBox(design(), [1], [1, 2])).toEqual({ x: 0, y: 0, width: 130, height: 50 });
    expect(selectionBox(design(), [], [])).toBeNull();
    expect(selectionBox(design(), [], [9])).toBeNull();
  });

  it("is the drawing's own box for drawn shapes alone", () => {
    const d = design();
    expect(selectionBox(d, [1], [])).toEqual(placedBox(d, [1]));
  });

  it("has a drawn shape where the stock shows it in a drawing that is scaled and mirrored, and a part where it lies", () => {
    // A page 100 wide, doubled and mirrored: the square from 0 to 10 lies from 180 to 200 of the stock.
    const d = design({ width: 100, height: 50, scale: 2, mirror: true });
    expect(selectionBox(d, [1], [])).toEqual({ x: 180, y: 0, width: 20, height: 20 });
    expect(selectionBox(d, [1], [1])).toEqual({ x: 20, y: 0, width: 180, height: 50 });
  });

  it("is round a part turned by an angle as the core has it", () => {
    const turned = design({ models: [{ ...bracket, turn: 90 }] });
    expect(selectionBox(turned, [], [1])).toEqual({ x: 20, y: 30, width: 20, height: 40 });
  });
});

describe("moving a selection", () => {
  it("moves drawn shapes alone as ever", () => {
    const d = design();
    expect(moveSelection(d, [1], [], 5, -2)).toEqual(moveOnBoard(d, [1], 5, -2));
  });

  it("moves a part with its shapes, and the drawn shapes beside it, by the same", () => {
    const moved = moveSelection(design(), [1], [1], 5, -2);
    expect(model(moved, 1).at).toEqual([25, 28]);
    expect(region(moved, 2).outer[0]).toEqual([25, 28]);
    expect(region(moved, 3).outer[0]).toEqual([30, 33]);
    expect(region(moved, 1).outer[0]).toEqual([5, -2]);
    // What is not selected stays.
    expect(model(moved, 2)).toBe(plate);
  });

  it("moves a drawn shape of a scaled, mirrored drawing as the stock shows it, beside the part", () => {
    const d = design({ width: 100, height: 50, scale: 2, mirror: true });
    const moved = moveSelection(d, [1], [1], 10, 4);
    expect(selectionBox(moved, [1], [])).toEqual({ x: 190, y: 4, width: 20, height: 20 });
    expect(model(moved, 1).at).toEqual([30, 34]);
  });

  it("is no change when it moves by nothing", () => {
    const d = design();
    expect(moveSelection(d, [1], [1], 0, 0)).toBe(d);
  });
});

describe("Z of the parts", () => {
  // Stock 12 mm thick: the bracket, 6 tall, stands on the bottom; the plate, 4 tall, is 2 off it.
  const T = 12;

  it("is 0 at the stock's top and less below it, of the part's top, middle or bottom", () => {
    expect(selectionZ(design(), [1], T, "bottom")).toBe(-12);
    expect(selectionZ(design(), [1], T, "middle")).toBe(-9);
    expect(selectionZ(design(), [1], T, "top")).toBe(-6);
    expect(selectionTall(design(), [1])).toBe(6);
    expect(selectionZ(design(), [], T, "top")).toBeNull();
    expect(selectionTall(design(), [])).toBeNull();
  });

  it("is of several parts together: their lowest bottom, highest top and the middle between", () => {
    expect(selectionZ(design(), [1, 2], T, "bottom")).toBe(-12);
    expect(selectionZ(design(), [1, 2], T, "top")).toBe(-6);
    expect(selectionZ(design(), [1, 2], T, "middle")).toBe(-9);
    expect(selectionTall(design(), [1, 2])).toBe(6);
    expect(selectionZ(design(), [2], T, "bottom")).toBe(-10);
    expect(selectionZ(design(), [2], T, "top")).toBe(-6);
  });

  it("typed, sets the lift: Z −12 of the bottom in a 12 mm stock is on the bottom", () => {
    const lifted = withSelectionZ(design(), [1], T, "top", -2);
    expect(model(lifted, 1).lift).toBe(4);
    // The part's shapes go up with it.
    expect(region(lifted, 2).feature!.floor).toBe(6);
    expect(model(withSelectionZ(lifted, [1], T, "bottom", -12), 1).lift).toBeUndefined();
    expect(model(withSelectionZ(lifted, [1], T, "middle", -7), 1).lift).toBe(2);
  });

  it("holds a part no lower than the stock's bottom", () => {
    expect(withSelectionZ(design(), [1], T, "bottom", -20)).toEqual(design());
    expect(model(withSelectionZ(design(), [2], T, "bottom", -30), 2).lift).toBeUndefined();
  });

  it("moves several parts by the same, the lowest going no lower than the bottom", () => {
    const up = withSelectionZ(design(), [1, 2], T, "bottom", -11);
    expect([model(up, 1).lift, model(up, 2).lift]).toEqual([1, 3]);
    const down = withSelectionZ(withSelectionZ(design(), [1], T, "bottom", -10), [1, 2], T, "bottom", -15);
    // The bracket was 2 off, the plate 2 off: both come down by 2.
    expect([model(down, 1).lift, model(down, 2).lift]).toEqual([undefined, undefined]);
  });

  it("is no change when it is what it is, or no number", () => {
    const d = design();
    expect(withSelectionZ(d, [1], T, "bottom", -12)).toBe(d);
    expect(withSelectionZ(d, [1], T, "bottom", NaN)).toBe(d);
    expect(withSelectionZ(d, [], T, "bottom", 0)).toBe(d);
  });
});

describe("flush with the stock's top, and sitting on its bottom", () => {
  it("puts each part's top at Z 0, or one taller than the stock on the bottom", () => {
    const flush = flushWithTop(design(), [1, 2], 12);
    expect([model(flush, 1).lift, model(flush, 2).lift]).toEqual([6, 8]);
    expect(selectionZ(flush, [1], 12, "top")).toBe(0);
    expect(selectionZ(flush, [2], 12, "top")).toBe(0);
    expect(region(flush, 3).feature!.floor).toBe(8);
    const thin = flushWithTop(design(), [1], 4);
    expect(model(thin, 1).lift).toBeUndefined();
  });

  it("puts each part on the stock's bottom", () => {
    const flush = flushWithTop(design(), [1], 12);
    const sat = sitOnBottom(flush, [1, 2]);
    expect([model(sat, 1).lift, model(sat, 2).lift]).toEqual([undefined, undefined]);
    expect(region(sat, 2).feature!.floor).toBe(2);
    const d = design({ models: [bracket] });
    expect(sitOnBottom(d, [1])).toBe(d);
  });
});

describe("centring a selection", () => {
  it("centres drawn shapes alone as ever", () => {
    const d = design();
    expect(centreSelection(d, [1], [], "x")).toEqual(centreOnBoard(d, [1], "x"));
    expect(centreSelection(d, [1], [9], "y")).toEqual(centreOnBoard(d, [1], "y"));
  });

  it("centres a part, and a part with shapes by their box together", () => {
    const one = centreSelection(design(), [], [1], "x");
    expect(model(one, 1).at).toEqual([80, 30]);
    expect(region(one, 2).outer[0]).toEqual([80, 30]);
    const both = centreSelection(design(), [1], [1], "y");
    // Their box runs from 0 to 50 up: its middle goes to 50.
    expect(model(both, 1).at).toEqual([20, 55]);
    expect(region(both, 1).outer[0]).toEqual([0, 25]);
  });

  it("centres on the stock as it is, in a scaled drawing", () => {
    const d = design({ width: 100, height: 50, scale: 2 });
    expect(model(centreSelection(d, [], [1], "x"), 1).at).toEqual([80, 30]);
  });
});

describe("what is said of a selection", () => {
  it("names a part, counts several, and counts the shapes beside them", () => {
    expect(selectionWords(design(), [1], [])).toBe("1 shape");
    expect(selectionWords(design(), [1, 4], [])).toBe("2 shapes");
    expect(selectionWords(design(), [], [1])).toBe("bracket.step");
    expect(selectionWords(design(), [1], [1])).toBe("bracket.step and 1 shape");
    expect(selectionWords(design(), [1, 4], [1, 2])).toBe("2 parts and 2 shapes");
    expect(selectionWords(design(), [], [1, 2])).toBe("2 parts");
  });

  it("gives a part's name and its size by its box: as it lies for a quarter turn, its own for another", () => {
    expect(partCaption(bracket)).toBe("bracket.step · 40 × 20 × 6 mm");
    expect(partSize({ ...bracket, turn: 90 })).toEqual([20, 40, 6]);
    expect(partSize({ ...bracket, turn: 30 })).toEqual([40, 20, 6]);
    expect(partCaption({ ...bracket, size: [40.004, 20.126, 6.5] })).toBe("bracket.step · 40 × 20.13 × 6.5 mm");
  });
});

describe("what a part in the selection greys", () => {
  it("greys nothing without a part, but the buttons that are for parts", () => {
    expect(partGreyed(2, 0)).toEqual({ size: null, mirror: null, keep: null, toLayer: null, turnXY: NO_PART, align: NO_PART });
  });

  it("lets one part alone be scaled, once its file is read and its shapes are written", () => {
    expect(partGreyed(0, 1).size).toBeNull();
    expect(partGreyed(0, 1, { read: false, writing: false }).size).toBe(NOT_READ);
    expect(partGreyed(0, 1, { read: true, writing: true }).size).toBe(WRITING);
    expect(partGreyed(0, 2).size).toBe(SCALE_ONE_PART);
    expect(partGreyed(1, 1).size).toBe(SCALE_ONE_PART);
    expect(SCALE_ONE_PART).toBe("Scale one part at a time");
  });

  it("greys mirror and Keep only with a part, and says why", () => {
    const greyed = partGreyed(0, 1);
    expect(greyed.mirror).toBe(NOT_MIRRORED);
    expect(greyed.keep).toBe(KEEP_ONLY_DRAWN);
    expect(KEEP_ONLY_DRAWN).toBe("Keep only is for drawn shapes");
    expect(greyed.align).toBeNull();
  });

  it("greys Move to layer only with parts alone: beside drawn shapes, those move", () => {
    expect(partGreyed(0, 1).toLayer).toBe(LAYER_DRAWN);
    expect(partGreyed(1, 1).toLayer).toBeNull();
  });

  it("greys turning about X and Y but for one part alone, read and not being written", () => {
    expect(partGreyed(1, 0).turnXY).toBe(NO_PART);
    expect(partGreyed(0, 2).turnXY).toBe(ONE_PART);
    expect(ONE_PART).toBe("One part at a time");
    expect(partGreyed(1, 1).turnXY).toBe(NOT_WITH_DRAWN);
    expect(NOT_WITH_DRAWN).toBe("Not with drawn shapes in the selection");
    expect(partGreyed(0, 1, { read: false, writing: false }).turnXY).toBe(NOT_READ);
    expect(NOT_READ).toBe("Not while its STEP file is not read");
    expect(partGreyed(0, 1, { read: true, writing: true }).turnXY).toBe(WRITING);
    expect(partGreyed(0, 1, { read: true, writing: false }).turnXY).toBeNull();
  });

  it("no longer has a word that a part is not for copying, deleting or turning about Z", () => {
    expect(Object.keys(partGreyed(1, 1)).sort()).toEqual(["align", "keep", "mirror", "size", "toLayer", "turnXY"]);
  });
});

describe("a part's box", () => {
  it("is had without the last digits that a quarter turn's cosine leaves", () => {
    const turned = { ...bracket, turn: 90 };
    expect(partBox(turned)).toEqual([20, 30, 40, 70]);
    expect(selectionBox(design({ models: [turned] }), [], [1])).toEqual({ x: 20, y: 30, width: 20, height: 40 });
    // A box that reaches exactly to the band's edge is inside it.
    expect(partsInBox(design({ models: [turned] }), [20, 30, 40, 70])).toEqual([1]);
  });
});

describe("a selection at the furthest a part may lie", () => {
  it("stops whole, the drawn shapes with the part, so that what is drawn over it stays on it", () => {
    const far = design({ models: [{ ...bracket, at: [MOST_AWAY - 10, 30] }] });
    const moved = moveSelection(far, [1], [1], 25, 0);
    expect(model(moved, 1).at).toEqual([MOST_AWAY, 30]);
    // The square went the 10 the part could, not the 25 asked.
    expect(region(moved, 1).outer[0]).toEqual([10, 0]);
    expect(region(moved, 2).outer[0]).toEqual([30, 30]);
  });

  it("stops several parts together, each by the same", () => {
    const far = design({ models: [{ ...bracket, at: [MOST_AWAY - 10, 30] }, { ...plate, at: [0, -MOST_AWAY + 3] }] });
    const moved = moveSelection(far, [], [1, 2], 25, -5);
    expect(model(moved, 1).at).toEqual([MOST_AWAY, 27]);
    expect(model(moved, 2).at).toEqual([10, -MOST_AWAY]);
  });
});

describe("Z at the limits", () => {
  const T = 12;
  it("may put a part above the stock's top", () => {
    const up = withSelectionZ(design(), [1], T, "bottom", 5);
    expect(model(up, 1).lift).toBe(17);
    expect(selectionZ(up, [1], T, "top")).toBe(11);
  });

  it("raises several parts by one amount, the highest going no higher than the core takes", () => {
    const near = design({ models: [{ ...bracket, lift: MOST_AWAY - 5 }, plate] });
    const up = withSelectionZ(near, [1, 2], T, "top", MOST_AWAY * 2);
    expect(model(up, 1).lift).toBe(MOST_AWAY);
    expect(model(up, 2).lift).toBe(7);
  });

  it("raises and flushes a part turned by an angle as one turned a quarter: its turn and place stay", () => {
    const turned = design({ models: [{ ...bracket, turn: 30 }] });
    const up = withSelectionZ(turned, [1], T, "top", -2);
    expect(model(up, 1)).toEqual({ ...bracket, turn: 30, lift: 4 });
    expect(region(up, 2).outer).toEqual(region(turned, 2).outer);
    expect(region(up, 2).feature!.floor).toBe(6);
    expect(model(flushWithTop(turned, [1], T), 1)).toEqual({ ...bracket, turn: 30, lift: 6 });
  });

  it("holds the flush lift no higher than the core takes", () => {
    expect(model(flushWithTop(design(), [1], MOST_AWAY * 2), 1).lift).toBe(MOST_AWAY);
  });
});

describe("whether flush and sit hold already", () => {
  it("both hold for a part as tall as the stock, standing on its bottom", () => {
    expect(alignHolds(design(), [1], 6)).toEqual({ flush: true, sit: true, centre: true });
    expect(alignHolds(design(), [1], 12)).toEqual({ flush: false, sit: true, centre: false });
    expect(alignHolds(flushWithTop(design(), [1], 12), [1], 12)).toEqual({ flush: true, sit: false, centre: false });
    expect(alignHolds(design(), [1, 2], 12)).toEqual({ flush: false, sit: false, centre: false });
    expect(alignHolds(design(), [], 12)).toEqual({ flush: false, sit: false, centre: false });
    expect(ALREADY).toBe("Already so");
  });
});

describe("centring a mixed selection on a scaled drawing", () => {
  it("puts the middle of the box round both on the middle of the stock as it is", () => {
    // A page 100 by 50 doubled: the stock is 200 by 100, the square lies from 0 to 20.
    const d = design({ width: 100, height: 50, scale: 2 });
    const centred = centreSelection(d, [1], [1], "x");
    // The box runs from 0 to 60: its middle, 30, goes to 100.
    expect(selectionBox(centred, [1], [1])).toEqual({ x: 70, y: 0, width: 60, height: 50 });
    expect(model(centred, 1).at).toEqual([90, 30]);
  });
});

describe("turning a selection about Z", () => {
  it("turns drawn shapes alone as ever", () => {
    const d = design();
    expect(turnSelection(d, [1], [], 90, [0, 0])).toEqual(rotateOnBoard(d, [1], 90));
  });

  it("turns a part as one with the shapes drawn over it, the reference point of the box staying put", () => {
    // A square drawn on the bracket, near its left end.
    const over = design({ regions: [...design().regions, { id: 4, outer: square(22, 32, 26, 36), holes: [] }] });
    const turned = turnSelection(over, [4], [1], 90, [0, 0]);
    expect(model(turned, 1).turn).toBe(90);
    // The box was 40 by 20 from (20, 30); it is 20 by 40 with its lower left corner where it was.
    expect(selectionBox(turned, [4], [1])).toEqual({ x: 20, y: 30, width: 20, height: 40 });
    // The square is where the turn takes that end of the bracket: still on it, and on its shape there.
    const square4 = placedBox(turned, [4])!;
    const shape2 = region(turned, 2).outer;
    const xs = shape2.map(([x]) => x);
    const ys = shape2.map(([, y]) => y);
    expect(square4.x >= Math.min(...xs) && square4.x + square4.width <= Math.max(...xs)).toBe(true);
    expect(square4.y >= Math.min(...ys) && square4.y + square4.height <= Math.max(...ys)).toBe(true);
    // At the bottom of the turned bracket: its left end went down.
    expect([square4.x, square4.y, square4.width, square4.height]).toEqual([34, 32, 4, 4]);
  });

  it("keeps the middle where it was with the middle as the reference point, and comes back after four quarters", () => {
    const d = design();
    const once = turnSelection(d, [1], [1], 90, [0.5, 0.5]);
    const box = selectionBox(d, [1], [1])!;
    const after = selectionBox(once, [1], [1])!;
    expect(after.x + after.width / 2).toBeCloseTo(box.x + box.width / 2, 9);
    expect(after.y + after.height / 2).toBeCloseTo(box.y + box.height / 2, 9);
    let back = d;
    for (let i = 0; i < 4; i++) back = turnSelection(back, [1], [1], 90, [0, 0]);
    expect(model(back, 1).at.map((v) => Math.round(v * 1e6) / 1e6)).toEqual(bracket.at);
    expect("turn" in model(back, 1)).toBe(false);
    expect(region(back, 1).outer.map(([x, y]) => [Math.round(x * 1e6) / 1e6 + 0, Math.round(y * 1e6) / 1e6 + 0])).toEqual(square(0, 0, 10, 10));
  });

  it("turns by any angle", () => {
    const turned = turnSelection(design(), [], [1], 30, [0, 0]);
    expect(model(turned, 1).turn).toBe(30);
    expect(selectionBox(turned, [], [1])!.x).toBeCloseTo(20, 6);
    expect(selectionBox(turned, [], [1])!.y).toBeCloseTo(30, 6);
  });
});

/** A project of the drawing, a step on the square and the bracket's shape 2, and one on the bracket's shape 3 alone. */
function project(d = design()): Project {
  return {
    id: "p",
    name: "Test",
    design: d,
    tools: [],
    base: { thickness: 12, material: "hardwood" },
    machine: { name: "Carvera Air", minRpm: 5000, maxRpm: 13000, rapidRate: 2000, travel: [300, 200], firstTool: 1 },
    setup: { safeHeight: 5, plungeClearance: 1, throughCut: 0.2, tabWidth: 4, tabSpacing: 40, tabThickness: 1, cutOutBorder: 5, rampAngle: 5, rampByMaterial: true, finishAllowance: 0.1, insertFitExtra: 0.5 },
    steps: [
      { id: "a", name: "Both", material: "hardwood", regionIds: [1, 2], task: { type: "pocket" } as never },
      { id: "b", name: "Hole", material: "hardwood", regionIds: [3], task: { type: "pocket" } as never },
    ],
  } as Project;
}

describe("copying a selection", () => {
  it("copies drawn shapes alone as ever", () => {
    const d = design();
    const copy = copySelection(d, [1], []);
    const was = duplicateShapes(d, [1], 5);
    expect(copy).toEqual({ design: was.design, shapes: was.ids, parts: [] });
  });

  it("makes a part's copy a second placing of its file, beside it, with its own shapes on its own locked layer", () => {
    const copy = copySelection(design(), [], [1]);
    expect(copy.parts).toEqual([3]);
    expect(copy.shapes).toEqual([]);
    const made = model(copy.design, 3);
    expect(made).toEqual({ ...bracket, id: 3, at: [65, 30] });
    const layer = copy.design.layers!.find((l) => l.model === 3)!;
    expect(layer).toEqual({ id: 2, name: "bracket.step 2", locked: true, model: 3 });
    const theirs = copy.design.regions.filter((r) => r.feature?.model === 3);
    expect(theirs.map((r) => [r.id, r.layer, r.outer[0], r.feature!.key])).toEqual([
      [4, 2, [65, 30], "k2"],
      [5, 2, [70, 35], "k3"],
    ]);
    // The original is as it was.
    expect(model(copy.design, 1)).toBe(bracket);
    expect(copy.design.regions.filter((r) => r.feature?.model === 1)).toEqual(design().regions.slice(1));
  });

  it("copies the drawn shapes with the part, the whole selection's width and the gap to the right", () => {
    const copy = copySelection(design(), [1], [1]);
    // The box runs from 0 to 60: the copies go 65 to the right.
    expect(model(copy.design, 3).at).toEqual([85, 30]);
    expect(placedBox(copy.design, copy.shapes)).toEqual({ x: 65, y: 0, width: 10, height: 10 });
  });

  it("copies in a scaled, mirrored drawing to the right as the stock shows it", () => {
    const d = design({ width: 100, height: 50, scale: 2, mirror: true });
    const copy = copySelection(d, [1], [1]);
    // The box runs from 20 to 200: 185 to the right.
    expect(model(copy.design, 3).at).toEqual([205, 30]);
    expect(placedBox(copy.design, copy.shapes)).toEqual({ x: 365, y: 0, width: 20, height: 20 });
  });

  it("does not copy a lost shape, and gives a part without shapes a copy without any", () => {
    const lost = design({ regions: [...design().regions.slice(0, 2), { ...partShape(3, 1, square(25, 35, 30, 40), 1), feature: { model: 1, key: "k3", kind: "area", floor: 2, lost: true } }] });
    expect(copySelection(lost, [], [1]).design.regions.filter((r) => r.feature?.model === 3).length).toBe(1);
    const bare = copySelection(design(), [], [2]);
    expect(model(bare.design, 3)).toEqual({ ...plate, id: 3, at: [135, 10] });
    expect(bare.design.layers!.some((l) => l.model === 3)).toBe(false);
  });
});

describe("deleting a selection", () => {
  it("takes drawn shapes away as ever, and a part with its shapes and its layer", () => {
    const p = project();
    expect(deleteSelection(p, [1], [])).toEqual(removeShapes(p, [1]));
    expect(deleteSelection(p, [], [1])).toEqual(removeModel(p, 1));
    const both = deleteSelection(p, [1], [1, 2]);
    expect(both.design!.models).toBeUndefined();
    expect(both.design!.regions).toEqual([]);
    expect(both.steps).toEqual([]);
  });

  it("asks of drawn shapes alone and of one part alone as before", () => {
    const p = project();
    expect(deleteQuestion(p, [1], [])).toBe('1 of these shapes is used by an inlay or operation. It will be taken out of it. Delete?');
    expect(deleteQuestion(p, [], [1])).toBe('2 of its shapes are used by an inlay or operation. "Hole" will have no shapes left and will be removed too. Remove "bracket.step"?');
    expect(deleteQuestion(p, [], [2])).toBeNull();
  });

  it("asks once of drawn shapes and parts together", () => {
    expect(deleteQuestion(project(), [1], [1])).toBe('3 of the shapes are used by an inlay or operation. "Both" and "Hole" will have no shapes left and will be removed too. Delete bracket.step and 1 shape?');
    expect(deleteQuestion(project({ ...design(), regions: [...design().regions, { id: 4, outer: square(150, 50, 160, 60), holes: [] }] }), [4], [2])).toBeNull();
  });
});

describe("taking away a part that a step turns", () => {
  const turned = (): Project => {
    const p = project();
    return {
      ...p,
      steps: [
        ...p.steps.map((s) => ({ ...s, task: defaultInlay("pocket") })),
        { id: "l", name: "Profile", material: "hardwood", regionIds: [], task: { ...defaultInlay("lathe"), model: 2 } as never },
        { id: "o", name: "Off", material: "hardwood", regionIds: [], task: { ...defaultInlay("part_off"), model: 2 } as never },
      ],
    };
  };
  const ids = (p: Project) => p.steps.map((s) => s.id);

  it("takes the steps too, of a part with no shapes, and leaves another part's", () => {
    expect(ids(removeModel(turned(), 2))).toEqual(["a", "b"]);
    expect(deleteSelection(turned(), [], [2])).toEqual(removeModel(turned(), 2));
    expect(ids(removeModel(turned(), 1))).toEqual(["a", "l", "o"]);
    expect(ids(deleteSelection(turned(), [1], [1, 2]))).toEqual([]);
  });

  it("says so before", () => {
    expect(deleteQuestion(turned(), [], [2])).toBe('"Profile" and "Off" turn it and will be removed too. Remove "plate.step"?');
    expect(deleteQuestion(turned(), [], [1, 2])).toBe('2 of the shapes are used by an inlay or operation. "Hole" will have no shapes left and will be removed too. "Profile" and "Off" turn a part deleted here and will be removed too. Delete 2 parts?');
    const drawnFree = { ...turned(), steps: turned().steps.slice(2, 3) };
    expect(deleteQuestion(drawnFree, [1], [2])).toBe('"Profile" turns a part deleted here and will be removed too. Delete plate.step and 1 shape?');
  });

  it("is one step to undo, and a part brought in next gets no step of the one that went", () => {
    const start: AppState = { ...initial, project: turned() };
    const gone = reducer(start, { type: "editDrawing", update: (p) => removeModel(p, 2) });
    expect(ids(gone.project)).toEqual(["a", "b"]);
    expect(ids(reducer(gone, { type: "undoDrawing" }).project)).toEqual(["a", "b", "l", "o"]);
  });

  it("takes a step made since the part was placed when the placing is taken back, and redo brings both", () => {
    const without = { ...turned(), steps: turned().steps.slice(0, 2), design: design({ models: [bracket] }) };
    const placed = reducer({ ...initial, project: without }, { type: "editDrawing", update: (p) => ({ ...p, design: design() }) });
    const since: AppState = { ...placed, project: { ...placed.project, steps: turned().steps } };
    const back = reducer(since, { type: "undoDrawing" });
    expect(ids(back.project)).toEqual(["a", "b"]);
    expect(ids(reducer(back, { type: "redoDrawing" }).project)).toEqual(["a", "b", "l", "o"]);
  });
});

describe("a Z the part cannot go to", () => {
  it("changes nothing, and so is no step to undo", async () => {
    const { inDrawing } = await import("../model/place");
    const d = design({ models: [bracket, { ...plate, lift: MOST_AWAY - 4 }] });
    expect(withSelectionZ(d, [1], 12, "top", -500)).toBe(d);
    expect(withSelectionZ(d, [2], 12, "bottom", MOST_AWAY * 3)).not.toBe(d);
    const top = withSelectionZ(d, [2], 12, "bottom", MOST_AWAY * 3);
    expect(withSelectionZ(top, [2], 12, "bottom", MOST_AWAY * 4)).toBe(top);
    const p = { design: d };
    expect(inDrawing(p, (one) => withSelectionZ(one, [1], 12, "top", -500))).toBe(p);
  });
});

describe("what deleting is refused", () => {
  it("is refused only where nothing would be left on the stock, and says why", () => {
    // Every drawn shape while a part stays, and every part while a drawn shape stays.
    expect(deleteRefused(design(), [1], [])).toBeNull();
    expect(deleteRefused(design(), [], [1, 2])).toBeNull();
    expect(deleteRefused(design(), [1], [1, 2])).toBe(NOTHING_LEFT);
    // Parts alone, all of them.
    expect(deleteRefused(design({ regions: design().regions.slice(1) }), [], [1, 2])).toBe(NOTHING_LEFT);
    // A drawing without parts is refused as before.
    const plain = design({ models: [], layers: undefined, regions: [drawn(1, square(0, 0, 10, 10))] });
    expect(deleteRefused(plain, [1], [])).toBe(NO_SHAPES_LEFT);
    expect(deleteRefused(design(), [], [])).toBeNull();
  });

  it("is what the Delete key, the button and the menu all do: refused, asked or done as one step", () => {
    const p = project();
    expect(planDelete(p, [1], [1, 2])).toEqual({ refused: NOTHING_LEFT });
    expect(planDelete(p, [], [])).toBeNull();
    const plan = planDelete(p, [1], []);
    expect(plan && "ask" in plan && plan.ask).toBe("1 of these shapes is used by an inlay or operation. It will be taken out of it. Delete?");
    if (!plan || !("update" in plan)) throw new Error("not planned");
    expect(plan.update(p)).toEqual(deleteSelection(p, [1], []));
    const parts = planDelete(p, [], [1, 2]);
    if (!parts || !("update" in parts)) throw new Error("not planned");
    expect(parts.update(p).design!.models).toBeUndefined();
    expect(parts.update(p).design!.regions.map((r) => r.id)).toEqual([1]);
  });
});

describe("a mixed selection turned about Z at the furthest a part may lie", () => {
  it("is held as one: the part stops, and what is drawn over it with it", () => {
    // The bracket at the very right of what the core takes, a square drawn on it.
    const far = design({ models: [{ ...bracket, at: [MOST_AWAY - 40, 30] }], regions: [drawn(4, square(MOST_AWAY - 38, 32, MOST_AWAY - 34, 36))] });
    // Its right end kept: turned, it is 20 wide, and its box's right edge stays at the limit, so its corner is 20 in.
    const turned = turnSelection(far, [4], [1], 90, [1, 0]);
    expect(model(turned, 1).at[0]).toBe(MOST_AWAY - 20);
    // With the left end kept the part would go past the limit by nothing: its corner stays where it was.
    const left = turnSelection(far, [4], [1], 90, [0, 0]);
    expect(model(left, 1).at).toEqual([MOST_AWAY - 40, 30]);
    // A turn whose box would reach past the limit: the whole selection stops at it, the square on the part.
    const over = design({ models: [{ ...bracket, at: [MOST_AWAY, 30], size: [10, 40, 6] }], regions: [drawn(4, square(MOST_AWAY + 2, 32, MOST_AWAY + 4, 34))] });
    const held = turnSelection(over, [4], [1], 90, [0.5, 0.5]);
    const turnedPart = model(held, 1);
    expect(turnedPart.at[0]).toBeLessThanOrEqual(MOST_AWAY);
    const [x0, y0, x1, y1] = partBox(turnedPart);
    const sq = placedBox(held, [4])!;
    expect(sq.x >= x0 && sq.x + sq.width <= x1 && sq.y >= y0 && sq.y + sq.height <= y1).toBe(true);
    // As it lies on the part: the square turned about the part's middle with it.
    const unheld = turnSelection(design({ models: [{ ...bracket, at: [0, 30], size: [10, 40, 6] }], regions: [drawn(4, square(2, 32, 4, 34))] }), [4], [1], 90, [0.5, 0.5]);
    const a = placedBox(unheld, [4])!;
    const pa = partBox(model(unheld, 1));
    expect([sq.x - x0, sq.y - y0].map((v) => Math.round(v * 1e6) / 1e6)).toEqual([a.x - pa[0], a.y - pa[1]].map((v) => Math.round(v * 1e6) / 1e6));
  });
});

describe("copies of parts, more", () => {
  it("of a part lifted and turned by an angle: its shapes at the same heights, turned as the original's, beside it", () => {
    const raised = { ...partShape(2, 1, square(20, 30, 60, 50), 1), feature: { model: 1, key: "k2", kind: "area" as const, floor: 5, top: 9, hole: { diameter: 3, end: "point" as const, angle: 118, tip: 4 } } };
    const d = design({ models: [{ ...bracket, lift: 3, turn: 30 }], regions: [drawn(1, square(0, 0, 10, 10)), raised] });
    const copy = copySelection(d, [], [1]);
    const original = region(copy.design, 2);
    const theirs = copy.design.regions.find((r) => r.feature?.model === 2)!;
    expect(theirs.feature).toEqual({ ...original.feature, model: 2 });
    const by = partBox(model(copy.design, 2))[0] - partBox(model(copy.design, 1))[0];
    expect(by).toBeCloseTo(selectionBox(d, [], [1])!.width + 5, 9);
    // The same outline, moved across by that and nothing else: no turn of its own.
    theirs.outer.forEach(([x, y], i) => {
      expect(x - original.outer[i][0]).toBeCloseTo(by, 9);
      expect(y).toBeCloseTo(original.outer[i][1], 9);
    });
    expect(model(copy.design, 2)).toEqual({ ...bracket, id: 2, lift: 3, turn: 30, at: [bracket.at[0] + by, bracket.at[1]] });
  });

  it("of several parts together: each its own id, layer and shapes, none of them in a step", () => {
    const d = design({ layers: [...design().layers!, { id: 2, name: "plate.step", locked: true, model: 2 }], regions: [...design().regions, partShape(4, 2, square(100, 10, 130, 40), 2)] });
    const p = project(d);
    const copy = copySelection(d, [], [1, 2]);
    expect(copy.parts).toEqual([3, 4]);
    const layers = copy.design.layers!.filter((l) => l.model === 3 || l.model === 4);
    expect(layers.map((l) => [l.id, l.name, l.model])).toEqual([
      [3, "bracket.step 2", 3],
      [4, "plate.step 2", 4],
    ]);
    const ids = copy.design.regions.map((r) => r.id);
    expect(new Set(ids).size).toBe(ids.length);
    const theirs = copy.design.regions.filter((r) => r.feature && r.feature.model >= 3).map((r) => r.id);
    expect(theirs.length).toBe(3);
    expect(p.steps.flatMap((step) => step.regionIds).some((id) => theirs.includes(id))).toBe(false);
    // The copies lie the width of both and the gap to the right: the box from 20 to 130.
    expect(model(copy.design, 3).at).toEqual([135, 30]);
    expect(model(copy.design, 4).at).toEqual([215, 10]);
  });
});

describe("a part whose STEP file is not read, or that has no shapes yet", () => {
  it("is selected as any part: by its outline or name, by a box round it, and from its card", async () => {
    const { pressedOn } = await import("./press");
    // The plate has no shapes and no layer; whether its file is read is nothing selecting asks.
    expect(partPickable(design(), 2)).toBe(true);
    expect(pressedOn(design(), null, 2)).toEqual({ id: 2, part: true });
    expect(partsInBox(design(), [99, 9, 131, 41])).toEqual([2]);
    expect(selectionBox(design(), [], [2])).toEqual({ x: 100, y: 10, width: 30, height: 30 });
  });

  it("is deleted, and its file reached: a new version can be brought whatever, the shapes written once the file is read", () => {
    const p = project();
    const plan = planDelete(p, [], [2]);
    if (!plan || !("update" in plan)) throw new Error("not planned");
    expect(plan.ask).toBeNull();
    expect(plan.update(p).design!.models!.map((m) => m.id)).toEqual([1]);
    expect(partFileGreyed({ read: false, writing: false, hasShapes: false })).toEqual({ replace: null, write: NOT_READ, writeLabel: "Write the shapes" });
    expect(partFileGreyed({ read: true, writing: false, hasShapes: false })).toEqual({ replace: null, write: null, writeLabel: "Write the shapes" });
    expect(partFileGreyed({ read: true, writing: false, hasShapes: true }).writeLabel).toBe("Write the shapes anew");
    expect(partFileGreyed({ read: true, writing: true, hasShapes: true })).toEqual({ replace: WRITING, write: WRITING, writeLabel: "Write the shapes anew" });
  });
});

describe("what a greyed button is called", () => {
  it("says to a screen reader why it is greyed, as its title says on hover", () => {
    expect(greyedName("Delete 2 parts (Delete)", NOTHING_LEFT)).toBe("Delete 2 parts (Delete): not now. This would leave nothing on the stock. To start over, replace the drawing.");
    expect(greyedName("Delete", null)).toBe("Delete");
    expect(greyedName("Copy beside (Ctrl+D)", undefined)).toBe("Copy beside (Ctrl+D)");
  });
});

describe("centred in the material's height", () => {
  it("puts each part's middle at half the thickness by itself, and is greyed where it holds or a part is taller", () => {
    const centred = centreInHeight(design(), [1, 2], 12);
    for (const id of [1, 2]) expect((model(centred, id).lift ?? 0) + model(centred, id).size[2] / 2).toBe(6);
    expect(alignHolds(centred, [1, 2], 12).centre).toBe(true);
    expect(tallerThanMaterial(design(), [1, 2], 12)).toBeNull();
    expect(tallerThanMaterial(design(), [1], 4)).toBe("Taller than the material");
  });
});
