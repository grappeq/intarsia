import { describe, expect, it } from "vitest";
import { dragged, grownAbout, handlesOf, percentOf, placeScaleHandles, spotOf, step, stretchedBox, typedFactors, type DragOf, type Pair, type ToView } from "./scaleSums";

const linked: DragOf = { id: "both", linked: true, size: [40, 20], base: [40, 20], anchor: [0, 0] };
const open: DragOf = { ...linked, linked: false };

describe("the handles of a selection", () => {
  it("are one while the proportions are kept, three while not, and none for a side that is not there", () => {
    expect(handlesOf([40, 20], true)).toEqual(["both"]);
    expect(handlesOf([40, 20], false)).toEqual(["both", "x", "y"]);
    expect(handlesOf([40, 0], false)).toEqual(["x"]);
    expect(handlesOf([0, 20], false)).toEqual(["y"]);
    expect(handlesOf([0, 20], true)).toEqual(["both"]);
    expect(handlesOf([0, 0], true)).toEqual([]);
  });
});

describe("steps", () => {
  it("are whole, caught at every half of the whole within 2.5 %; Shift by 10, Ctrl free", () => {
    expect(step(117.4, 100, 100, {})).toBe(117);
    expect([step(102.4, 110, 100, {}), step(97.6, 110, 100, {}), step(148, 100, 100, {}), step(202, 100, 100, {})]).toEqual([100, 100, 150, 200]);
    expect(step(103, 100, 100, {})).toBe(103);
    // The whole of a size: 50 % of 40 mm is 20 mm.
    expect([step(20.6, 40, 40, {}), step(21.4, 40, 40, {})]).toEqual([20, 21]);
    expect([step(117.4, 100, 100, { shift: true }), step(2, 100, 100, { shift: true })]).toEqual([120, 10]);
    expect(step(117.437, 100, 100, { ctrl: true })).toBe(117.437);
  });

  it("never go the other way than the drag, and leave alone what is moved by less than half of one", () => {
    // Sides shorter than a step, dragged smaller and larger.
    expect([step(4, 6, 6, { shift: true }), step(0.55, 0.6, 0.6, {}), step(0.7, 1.3, 1.3, {})]).toEqual([6, 0.6, 1]);
    expect([step(12, 6, 6, { shift: true }), step(1.3, 0.6, 0.6, {})]).toEqual([10, 1]);
    // A shape at 6 % of its starting size, the chain closed.
    expect(step(4, 6, 100, { shift: true })).toBe(6);
    expect([step(20.6, 20.4, 20.4, {}), step(20.4, 20.4, 20.4, {})]).toEqual([20.4, 20.4]);
  });
});

describe("a drag", () => {
  it("with the chain closed goes by whole percent of the starting size", () => {
    // The far corner is (40, 20) from the reference point: 8 across and 4 up is a fifth more.
    expect(dragged(linked, [8, 4], {})).toEqual({ fx: 1.2, fy: 1.2, label: "120%" });
    // Already at twice the starting size.
    expect(dragged({ ...linked, size: [80, 40] }, [8, 4], {})).toEqual({ fx: 1.1, fy: 1.1, label: "220%" });
  });

  it("with the chain open goes by whole mm, each side its own", () => {
    expect(dragged({ ...open, id: "x" }, [12, 7], {})).toEqual({ fx: 1.3, fy: 1, label: "+12 mm" });
    expect(dragged({ ...open, id: "y" }, [12, -7], {})).toEqual({ fx: 1, fy: 0.65, label: "−7 mm" });
    expect(dragged(open, [9, 31], {})).toEqual({ fx: 49 / 40, fy: 51 / 20, label: "+9 × +31 mm" });
  });

  it("does not make a short side longer where it is dragged shorter", () => {
    const short: DragOf = { ...open, id: "x", size: [6, 20], base: [6, 20] };
    for (const by of [-0.2, -1, -3, -20]) for (const keys of [{}, { shift: true }]) expect(dragged(short, [by, 0], keys).fx).toBeLessThanOrEqual(1);
    const tiny: DragOf = { ...short, size: [0.6, 20], base: [0.6, 20] };
    for (const by of [-0.05, -0.55, -5]) for (const keys of [{}, { shift: true }]) expect(dragged(tiny, [by, 0], keys).fx).toBeLessThanOrEqual(1);
  });

  it("of the corner along one side leaves the other side as it is", () => {
    expect(dragged({ ...open, size: [40, 20.4], base: [40, 20.4] }, [12, 0], {})).toEqual({ fx: 1.3, fy: 1, label: "+12 × 0 mm" });
  });

  it("changes nothing where it is where it began, for any handle", () => {
    for (const of of [linked, open, { ...open, id: "x" as const }, { ...linked, size: [40.4, 20] as Pair }]) {
      const got = dragged(of, null, {});
      expect([got.fx, got.fy]).toEqual([1, 1]);
    }
  });

  it("never goes through zero, and no side under half a millimetre", () => {
    const flat = dragged(linked, [-500, -500], {});
    expect(flat.fy * 20).toBeCloseTo(0.5, 9);
    expect(flat.fx).toBe(flat.fy);
    const apart = dragged(open, [-500, -500], { ctrl: true });
    expect([apart.fx * 40, apart.fy * 20]).toEqual([expect.closeTo(0.5, 9), expect.closeTo(0.5, 9)]);
  });

  it("goes away from the reference point wherever that is", () => {
    // Reference point at the right: dragging left makes it wider.
    expect(dragged({ ...open, id: "x", anchor: [1, 0] }, [-10, 0], {}).fx).toBe(1.25);
    expect(dragged({ ...open, id: "x", anchor: [0.5, 0] }, [5, 0], {}).fx).toBe(1.25);
  });

  it("scales a line by the side it has", () => {
    const line: DragOf = { ...linked, size: [40, 0], base: [40, 0] };
    expect(dragged(line, [20, 7], {})).toEqual({ fx: 1.5, fy: 1.5, label: "150%" });
    expect(dragged({ ...line, linked: false, id: "x" }, [10, 3], {})).toEqual({ fx: 1.25, fy: 1, label: "+10 mm" });
  });
});

describe("a part", () => {
  it("stops at its limits, and not at the least side of a drawn shape", () => {
    const small: DragOf = { id: "both", linked: true, size: [2, 2], base: [2, 2], anchor: [0, 0], limits: [10, 1000] };
    expect(dragged(small, [-50, -50], {})).toMatchObject({ label: "10%" });
    expect(dragged(small, [-50, -50], {}).fx).toBeCloseTo(0.1, 12);
    expect(dragged(small, [500, 500], { ctrl: true })).toMatchObject({ fx: 10, label: "1000%" });
    expect(dragged(small, null, {})).toMatchObject({ fx: 1, label: "100%" });
  });

  it("grows about the point, stays on the bottom where it stood on it, and goes no lower", () => {
    expect(grownAbout([20, 30, 6], [10, 10, 6], 2, 0)).toEqual([30, 50, 12]);
    // Lifted 4, about its top at 10: the bottom would go to -2, and is held at 0.
    expect(grownAbout([0, 0, 4], [0, 0, 10], 2, 4)).toEqual([0, 0, 0]);
    expect(grownAbout([0, 0, 10], [0, 0, 10], 1.5, 4)).toEqual([0, 0, 10]);
  });
});

describe("a typed number", () => {
  it("scales both with the chain closed, one with it open, and the percentage always both", () => {
    expect(typedFactors("w", 60, [40, 20], [40, 20], true)).toEqual([1.5, 1.5]);
    expect(typedFactors("h", 30, [40, 20], [40, 20], false)).toEqual([1, 1.5]);
    // Both to half of the starting size, from a size scaled apart.
    expect(typedFactors("percent", 50, [80, 20], [40, 20], false)).toEqual([0.25, 0.5]);
  });

  it("is put back where it is not positive, and changes nothing where it is the same", () => {
    for (const v of [0, -3, NaN]) expect(typedFactors("w", v, [40, 20], [40, 20], true)).toBeNull();
    expect(typedFactors("w", 40, [40.0000001, 20], [40, 20], true)).toBeNull();
    expect(typedFactors("percent", 100, [40, 20], [40, 20], true)).toBeNull();
  });

  it("goes no smaller than half a millimetre a side, and keeps the proportions at it", () => {
    expect(typedFactors("w", 0.01, [40, 20], [40, 20], false)).toEqual([0.0125, 1]);
    expect(typedFactors("w", 0.01, [40, 20], [40, 20], true)).toEqual([0.025, 0.025]);
    expect(typedFactors("percent", 0.1, [40, 20], [40, 20], true)).toEqual([0.025, 0.025]);
  });

  it("brings the starting size back with 100, also where a side was thinner than the least", () => {
    expect(typedFactors("percent", 100, [80, 0.8], [40, 0.4], true)).toEqual([0.5, 0.5]);
  });

  it("does nothing by a side a line does not have, and scales it by the other or the percentage", () => {
    expect(typedFactors("h", 5, [40, 0], [40, 0], true)).toBeNull();
    expect(typedFactors("w", 80, [40, 0], [40, 0], true)).toEqual([2, 2]);
    expect(typedFactors("percent", 50, [0, 20], [0, 20], false)).toEqual([1, 0.5]);
  });
});

describe("the percentage", () => {
  it("is of the starting size, and none where the sides went apart", () => {
    expect(percentOf([40, 20], [40, 20])).toBe(100);
    expect(percentOf([60, 30], [40, 20])).toBe(150);
    expect(percentOf([60, 20], [40, 20])).toBeNull();
    expect(percentOf([60, 0], [40, 0])).toBe(150);
  });
});

describe("where the handles lie", () => {
  const box = { x: 100, y: 50, width: 40, height: 20 };
  const toView: ToView = (x, y) => [x, 200 - y];
  const view = { handles: ["both", "x", "y"] as const, box, anchor: [0, 0] as const, toView, unit: 0.5, inside: [0, 0, 200, 200] as const, blocked: [], reach: 7.5 };
  const at = (more: object = {}) => {
    const of = { ...view, ...more };
    const places = placeScaleHandles(of);
    return Object.fromEntries(Object.entries(places).map(([id, place]) => [id, spotOf(of.box, place!, toView, of.unit)])) as Record<string, [number, number]>;
  };

  it("is a little outside the frame, away from the reference point", () => {
    const spots = at();
    expect(spots.x).toEqual([148.5, 140]);
    expect(spots.y).toEqual([120, 121.5]);
    expect(spots.both[0]).toBeCloseTo(140 + 8.5 / Math.SQRT2);
    expect(spots.both[1]).toBeCloseTo(130 - 8.5 / Math.SQRT2);
    // A middle row or column of the grid: right and top.
    expect(at({ anchor: [0.5, 0.5] }).x[0]).toBeGreaterThan(140);
    expect(at({ anchor: [1, 1] }).x[0]).toBeLessThan(100);
  });

  it("moves to a clear place where it would be out of view or under what floats there", () => {
    // The view ends at x 135, short of the right side.
    const cut = at({ inside: [0, 0, 135, 200] });
    for (const [x] of Object.values(cut)) expect(x).toBeLessThanOrEqual(127.5);
    const blocked: [number, number, number, number] = [140, 130, 160, 150];
    const under = at({ blocked: [blocked] }).x;
    expect(under[0] < blocked[0] - 7.5 || under[1] < blocked[1] - 7.5).toBe(true);
  });

  it("is held at the view's edge where the whole selection is out of view", () => {
    for (const [x, y] of Object.values(at({ inside: [0, 0, 50, 60] }))) {
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThanOrEqual(50);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y).toBeLessThanOrEqual(60);
    }
  });

  it("goes with the frame as it is stretched", () => {
    const place = placeScaleHandles(view).x!;
    expect(spotOf(stretchedBox(box, [0, 0], 2, 1), place, toView, 0.5)).toEqual([188.5, 140]);
  });
});
