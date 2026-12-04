import { describe, expect, it } from "vitest";
import type { Design } from "../core/types";
import { nothingLeftLine, offsetAreas, offsetDelta, offsetLayer } from "./offset";

const square = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];

function design(): Design {
  return {
    sourceName: "",
    width: 100,
    height: 100,
    scale: 2,
    mirror: false,
    layers: [
      { id: 0, name: "Layer 1" },
      { id: 1, name: "Hidden", hidden: true },
      { id: 2, name: "Locked", locked: true },
    ],
    regions: [
      { id: 0, outer: square(0, 0, 10, 10), holes: [[...square(2, 2, 4, 4)].reverse()] },
      { id: 1, outer: [[20, 0], [30, 0]], holes: [], open: true },
      { id: 2, outer: square(40, 0, 50, 10), holes: [] },
    ],
  };
}

describe("what an offset asks of the core", () => {
  it("takes the shapes named as areas, once each, in the order named, and leaves the open lines out", () => {
    const asked = offsetAreas(design(), [2, 1, 0, 2, 9]);
    expect(asked.ids).toEqual([2, 0]);
    expect(asked.lines).toEqual([1]);
    expect(asked.areas[1].holes).toHaveLength(1);
  });

  it("asks in the drawing's millimetres for a distance on the stock", () => {
    expect(offsetDelta(design(), 3)).toBe(1.5);
    expect(offsetDelta(design(), -3)).toBe(-1.5);
  });

  it("goes on the layer drawn on, and not on a hidden or locked one", () => {
    expect(offsetLayer(design(), null)).toEqual({ layer: 0 });
    expect(offsetLayer(design(), 1)).toEqual({ refused: 'The layer "Hidden" is hidden. Choose another layer to draw on, or show it.' });
    expect(offsetLayer(design(), 2)).toEqual({ refused: 'The layer "Locked" is locked. Choose another layer to draw on, or unlock it.' });
  });
});

describe("the line said when nothing is left", () => {
  it("says nothing when something came of each, and in one line what came to nothing", () => {
    expect(nothingLeftLine(2, 0, -2)).toBeNull();
    expect(nothingLeftLine(1, 1, -2)).toBe("Nothing is left of the shape 2 mm in.");
    expect(nothingLeftLine(3, 3, -0.5)).toBe("Nothing is left of the 3 shapes 0.5 mm in.");
    expect(nothingLeftLine(3, 1, -2)).toBe("Nothing is left of 1 of the 3 shapes 2 mm in.");
  });
});
