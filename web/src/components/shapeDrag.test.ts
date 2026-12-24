import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { Design } from "../core/types";
import { howToDrag, shapeDragBegins, shapePress } from "./shapeDrag";

const design: Design = { sourceName: "", width: 100, height: 100, scale: 1, mirror: false, regions: [{ id: 1, outer: [[0, 0], [10, 0], [10, 10]], holes: [] }], layers: [] };

describe("a press on a shape, dragged", () => {
  const press = (add: boolean, selection: number[], shift = false) => shapePress(design, { region: 1, part: null, add, shift, selection, parts: [], x: 5, y: 6, from: [1, 2] })!;

  it("is no press on the empty material, and holds whether the shape was selected", () => {
    expect(shapePress(design, { region: null, part: null, add: false, shift: false, selection: [], parts: [], x: 0, y: 0, from: [0, 0] })).toBeNull();
    expect(press(false, [1]).hold).toEqual({ on: { id: 1, part: false }, add: false, was: true });
    expect(press(true, [7]).hold.was).toBe(false);
  });

  it("drags the selection only from what was selected and where the mode drags, also with Ctrl held", () => {
    expect(shapeDragBegins(press(false, [1]), true)).toBe("selection");
    expect(shapeDragBegins(press(true, [1]), true)).toBe("selection");
  });

  it("never moves from a press with Shift, which adds or takes away: a click that slips jumps nowhere", () => {
    expect(shapeDragBegins(press(true, [1], true), true)).toMatchObject({ kind: "empty", add: true });
  });

  it("says M is to be pressed only where Move is not on", () => {
    expect(howToDrag(false)).toBe("Press M to drag it");
    expect(howToDrag(true, "them")).toBe("Drag them to move them");
  });

  it("draws a box to select with in every other case: no such mode, or what was not selected", () => {
    const box = { kind: "empty", x: 5, y: 6, moved: true, from: [1, 2] };
    expect(shapeDragBegins(press(false, [1]), false)).toEqual({ ...box, add: false });
    expect(shapeDragBegins(press(false, []), true)).toEqual({ ...box, add: false });
    expect(shapeDragBegins(press(true, [7]), true)).toEqual({ ...box, add: true });
    expect(shapeDragBegins(press(false, []), false)).toEqual({ ...box, add: false });
  });
});
