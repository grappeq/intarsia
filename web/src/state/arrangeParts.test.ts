// A selection in Edit that holds parts beside drawn shapes: its box, moving it, the parts' height in the stock, centring, aligning,
// and what of the bar a part greys.

import { describe, expect, it } from "vitest";
import type { Design, DesignRegion, PlacedModel, Ring } from "../core/types";
import { moveOnBoard, placedBox, centreOnBoard } from "./arrange";
import {
  KEEP_ONLY_DRAWN,
  KEEPS_SIZE,
  KEEPS_SIZE_AND_HAND,
  LAYER_DRAWN,
  NO_PART,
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
    expect(partGreyed(2, 0)).toEqual({ size: null, mirror: null, keep: null, toLayer: null, copy: null, remove: null, turn: null, align: NO_PART });
  });

  it("greys size, mirror and Keep only with a part, and says why", () => {
    const greyed = partGreyed(0, 1);
    expect(greyed.size).toBe(KEEPS_SIZE);
    expect(KEEPS_SIZE).toBe("A part keeps its size");
    expect(greyed.mirror).toBe(KEEPS_SIZE_AND_HAND);
    expect(greyed.keep).toBe(KEEP_ONLY_DRAWN);
    expect(KEEP_ONLY_DRAWN).toBe("Keep only is for drawn shapes");
    expect(greyed.align).toBeNull();
  });

  it("greys Move to layer only with parts alone: beside drawn shapes, those move", () => {
    expect(partGreyed(0, 1).toLayer).toBe(LAYER_DRAWN);
    expect(partGreyed(1, 1).toLayer).toBeNull();
  });

  it("greys copying, deleting and turning with a part, for now", () => {
    const greyed = partGreyed(1, 2);
    expect([greyed.copy, greyed.remove, greyed.turn].every((why) => typeof why === "string" && why.length > 0)).toBe(true);
  });
});
