import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import { squareGesture, squarePress, stretchedBox } from "./ResizeSquares";

const box = { x: 10, y: 20, width: 40, height: 20 };
/** The top right corner, and the right side. */
const CORNER = 4;
const SIDE = 3;
const plain = { middle: false, apart: false };

describe("a drag of a square handle", () => {
  it("keeps a corner's proportions, about the opposite corner", () => {
    const done = squareGesture(squarePress(CORNER, box, 0, 0), 20, 2, plain);
    expect([done.fx, done.fy, done.anchor]).toEqual([1.5, 1.5, [0, 0]]);
    expect(stretchedBox(box, done)).toEqual({ x: 10, y: 20, width: 60, height: 30 });
  });

  it("lets width and height go their own ways with Shift", () => {
    const done = squareGesture(squarePress(CORNER, box, 0, 0), 20, 2, { ...plain, apart: true });
    expect([done.fx, done.fy]).toEqual([1.5, 1.1]);
  });

  it("stretches about the middle with Ctrl", () => {
    const done = squareGesture(squarePress(SIDE, box, 0, 0), 10, 5, { ...plain, middle: true });
    expect([done.fx, done.fy, done.anchor]).toEqual([1.5, 1, [0.5, 0.5]]);
    expect(stretchedBox(box, done)).toEqual({ x: 0, y: 20, width: 60, height: 20 });
  });

  it("goes no smaller than half a millimetre, dragged past the other side", () => {
    const done = squareGesture(squarePress(SIDE, box, 0, 0), -100, 0, plain);
    expect(stretchedBox(box, done)).toEqual({ x: 10, y: 20, width: 0.5, height: 20 });
  });
});
