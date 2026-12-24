// The sums of the Move mode: the steps and what a drag catches on, the lines of sight, and the words.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { Design, PlacedModel } from "../core/types";
import { alongAxis, boxMoved, catchPlaces, catchWithin, caughtLines, moveLabel, onLevel, pointIn, selectionBox3, shares, signed, stepMove, type CatchPlace } from "./moveSums";

const part = (id: number, at: [number, number], size: [number, number, number], lift?: number): PlacedModel => ({ id, fingerprint: "f", name: `${id}.step`, up: "+z", at, size, ...(lift === undefined ? {} : { lift }) });
const square = (id: number, x0: number, y0: number, x1: number, y1: number, layer = 0) => ({ id, layer, outer: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] as [number, number][], holes: [] });
const design = (more: Partial<Design> = {}): Design => ({ sourceName: "", width: 200, height: 100, scale: 1, mirror: false, layers: [], regions: [square(1, 10, 10, 30, 20)], models: [part(1, [50, 40], [40, 20, 6], 2), part(2, [120, 10], [30, 30, 10])], ...more });

const places: CatchPlace[] = [
  { v: 0, span: [0, 100] },
  { v: 100, span: [0, 100] },
  { v: 50, own: "mid", span: [0, 100] },
];
/** A selection from 20.3 to 30.3, its reference point on its low side. */
const from = { shown: 20.3, box: [20.3, 30.3] as [number, number], places, within: 2.5 };

describe("the steps of a drag", () => {
  it("go to whole millimetres of the place as its field shows it, with Shift to tens, with Ctrl free", () => {
    expect(20.3 + stepMove("x", 4.1, {}, from).by).toBeCloseTo(24, 9);
    expect(20.3 + stepMove("x", 4.1, { shift: true }, from).by).toBeCloseTo(20, 9);
    expect(stepMove("x", 4.1234, { ctrl: true }, from)).toEqual({ by: 4.1234, caught: null });
  });

  it("catch a side on a side and a middle on a middle, the nearest first", () => {
    // The low side 1.2 from 0: it catches there, and not at a whole millimetre.
    expect(stepMove("x", -19.1, {}, from)).toMatchObject({ by: -20.3, caught: { v: 0, axis: "x" } });
    // The high side near the far edge.
    expect(stepMove("x", 68, {}, from)).toMatchObject({ caught: { v: 100 } });
    expect(stepMove("x", 68, {}, from).by).toBeCloseTo(69.7, 9);
    // The middle, 25.3, near 50: by 24.7. A side near 50 does not catch on it.
    expect(stepMove("x", 24, {}, from)).toMatchObject({ by: 24.7, caught: { v: 50, own: "mid" } });
    expect(stepMove("x", 29.5, {}, from).caught).toBeNull();
    // Of two in reach, the nearer.
    const two = { ...from, places: [{ v: 32, span: [0, 0] }, { v: 33, span: [0, 0] }] as CatchPlace[] };
    expect(stepMove("x", 2.4, {}, two).caught).toMatchObject({ v: 33 });
    expect(stepMove("x", 2, {}, two).caught).toMatchObject({ v: 32 });
  });

  it("catch nothing with Shift or Ctrl", () => {
    expect(stepMove("x", -19.1, { shift: true }, from).caught).toBeNull();
    expect(stepMove("x", -19.1, { ctrl: true }, from).caught).toBeNull();
  });

  it("catch within 7 px of the screen and never more than 2.5 mm", () => {
    expect(catchWithin(1)).toBe(2.5);
    expect(catchWithin(14)).toBe(0.5);
    expect(catchWithin(0)).toBe(2.5);
    expect(stepMove("x", -17.7, {}, from).caught).toBeNull();
  });
});

describe("what a selection catches on", () => {
  const spots = (d: Design, shapes: number[], parts: number[]) => catchPlaces(d, shapes, parts, 12).x.map((p) => p.v);

  it("is the material and what is not selected, a part by its box", () => {
    expect(spots(design(), [], [1])).toEqual([0, 200, 100, 10, 30, 20, 120, 150, 135]);
    expect(spots(design(), [1], [1, 2])).toEqual([0, 200, 100]);
  });

  it("leaves out what is on a hidden layer", () => {
    const d = design({ layers: [{ id: 0, name: "a", hidden: true }, { id: 1, name: "p", hidden: true, model: 2 }] });
    expect(spots(d, [], [1])).toEqual([0, 200, 100]);
  });

  it("takes drawn shapes as they lie in a mirrored and scaled drawing", () => {
    const d = design({ width: 100, height: 50, scale: 2, mirror: true, models: [] });
    expect(spots(d, [], [])).toEqual([0, 200, 100, 140, 180, 160]);
  });

  it("up and down, is the material's bottom, top and middle, each for its own side", () => {
    expect(catchPlaces(design(), [], [1], 12).z.map((p) => [p.v, p.own])).toEqual([[0, "min"], [12, "max"], [6, "mid"]]);
  });
});

describe("the box of a selection", () => {
  it("is across of all of it, and up and down of its parts, or the material's top", () => {
    expect(selectionBox3(design(), [1], [1], 12)).toEqual({ lo: [10, 10, 2], hi: [90, 60, 8] });
    expect(selectionBox3(design(), [1], [], 12)).toEqual({ lo: [10, 10, 12], hi: [30, 20, 12] });
    expect(selectionBox3(design(), [], [], 12)).toBeNull();
    expect(pointIn({ lo: [0, 0, 0], hi: [10, 20, 4] }, shares([0.5, 1], "middle"))).toEqual([5, 20, 2]);
    expect(boxMoved({ lo: [0, 0, 0], hi: [1, 1, 1] }, [1, 2, 3])).toEqual({ lo: [1, 2, 3], hi: [2, 3, 4] });
  });
});

describe("the lines of sight", () => {
  it("say how far along an axis the pointer is, and nothing seen end on", () => {
    const down = { origin: [30, 7, 100] as [number, number, number], direction: [0, 0, -1] as [number, number, number] };
    expect(alongAxis(down, [10, 0, 0], "x")).toBeCloseTo(20, 9);
    expect(alongAxis(down, [10, 0, 0], "z")).toBeNull();
    expect(alongAxis({ ...down, direction: [0.05, 0, -1] }, [10, 0, 0], "z")).toBeNull();
  });

  it("meet a level, and not where they run along it or away from it", () => {
    expect(onLevel({ origin: [0, 0, 10], direction: [1, 0, -1] }, 0)).toEqual([10, 0, 0]);
    expect(onLevel({ origin: [0, 0, 10], direction: [1, 0, 0] }, 0)).toBeNull();
    expect(onLevel({ origin: [0, 0, 10], direction: [1, 0, 1] }, 0)).toBeNull();
  });
});

describe("the words of a drag", () => {
  it("have a sign, a true minus and at most two decimals", () => {
    expect([signed(12), signed(-3), signed(0), signed(1.23456), signed(-0.001)]).toEqual(["+12", "−3", "0", "+1.23", "0"]);
    expect(moveLabel("y", [0, -3, 0])).toBe("−3 mm");
    expect(moveLabel("body", [12, -3, 0])).toBe("+12 × −3 mm");
  });

  it("show what was caught by a line over both boxes, or the material's outline at that height", () => {
    const box = { lo: [10, 10, 0] as [number, number, number], hi: [20, 20, 6] as [number, number, number] };
    expect(caughtLines([{ axis: "x", v: 10, span: [30, 40] }], box, [200, 100, 12], 2)).toEqual([[[10, 8, 6], [10, 42, 6]]]);
    const rim = caughtLines([{ axis: "z", v: 12, own: "max", span: [0, 0] }], box, [200, 100, 12], 2);
    expect(rim).toHaveLength(4);
    expect(rim[1]).toEqual([[200, 0, 12], [200, 100, 12]]);
  });
});
