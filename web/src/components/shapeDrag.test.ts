import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { Design } from "../core/types";
import { draggedWith, moveGesture, shapeDragBegins, shapePress } from "./shapeDrag";

const design: Design = { sourceName: "", width: 100, height: 100, scale: 1, mirror: false, regions: [{ id: 1, outer: [[0, 0], [10, 0], [10, 10]], holes: [] }], layers: [] };

describe("the move of a drag", () => {
  it("goes both ways, and with Shift only the longer one", () => {
    expect(moveGesture(5, -3, false)).toEqual({ kind: "move", dx: 5, dy: -3 });
    expect(moveGesture(5, -3, true)).toEqual({ kind: "move", dx: 5, dy: 0 });
    expect(moveGesture(2, -3, true)).toEqual({ kind: "move", dx: 0, dy: -3 });
    expect(moveGesture(3, -3, true)).toEqual({ kind: "move", dx: 3, dy: 0 });
  });
});

describe("a press on a shape, dragged", () => {
  const press = (add: boolean, selection: number[]) => shapePress(design, { region: 1, part: null, add, selection, parts: [], x: 5, y: 6, from: [1, 2] }, () => undefined)!;

  it("goes on as the plain move, what was pressed with Shift added first", () => {
    const done: unknown[] = [];
    const down = press(true, [7]);
    expect(shapeDragBegins(down, (action) => void done.push(action))).toBe(down);
    expect(done).toEqual([{ type: "clickRegion", id: 1, add: true }]);
    expect(down.from).toEqual([1, 2]);
  });

  it("drags the selection with what was pressed, a shape among the shapes and a part among the parts", () => {
    expect(draggedWith(press(true, [7]).hold, [7], [3])).toEqual({ shapes: [7, 1], parts: [3] });
    expect(draggedWith(press(false, [1]).hold, [1], [])).toEqual({ shapes: [1], parts: [] });
    expect(draggedWith({ on: { id: 3, part: true }, add: false, was: false }, [7], [])).toEqual({ shapes: [7], parts: [3] });
  });
});
