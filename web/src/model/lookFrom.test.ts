import { describe, expect, it } from "vitest";
import { middleOf, mirroredHeight, mirroredPosition, positionFor, sideOfCamera, straightDownPosition, viewFor } from "./lookFrom";
import { straightDown } from "./joinedRings";

describe("the camera turned to look straight down", () => {
  it("keeps the target and the distance, and looks down from above", () => {
    const target: [number, number, number] = [50, 30, -1];
    const to = straightDownPosition([50, -40, 60], target);
    expect(straightDown(to, target)).toBe(true);
    expect(Math.hypot(to[0] - 50, to[1] - 30, to[2] + 1)).toBeCloseTo(Math.hypot(0, 70, 61), 6);
    // It stays on the side it looked from, a little off the pole.
    expect(to[1]).toBeLessThan(30);
  });

  it("comes up from below, and stands where it is when it already looks down", () => {
    const target: [number, number, number] = [0, 0, -2];
    expect(straightDown(straightDownPosition([20, 0, -30], target), target)).toBe(true);
    const near: [number, number, number] = [1, 1, 80];
    expect(straightDownPosition(near, target)).toBe(near);
    expect(straightDown(straightDownPosition([0, 0, -10], target), target)).toBe(true);
  });
});

describe("the camera's side of the stock", () => {
  it("is above or below the middle plane, which lies half the thickness down", () => {
    expect(middleOf(4)).toBe(-2);
    expect(sideOfCamera(30, 4)).toBe("above");
    expect(sideOfCamera(-2, 4)).toBe("above");
    expect(sideOfCamera(-2.01, 4)).toBe("below");
    expect(sideOfCamera(-30, 4)).toBe("below");
  });

  it("mirrors the height above the middle plane, and back again", () => {
    expect(mirroredHeight(28, 4)).toBe(-32);
    expect(mirroredHeight(mirroredHeight(28, 4), 4)).toBe(28);
    expect(mirroredHeight(-2, 4)).toBe(-2);
  });

  it("keeps across and along, so that left stays left", () => {
    expect(mirroredPosition([10, -50, 40], 6)).toEqual([10, -50, -46]);
  });

  it("goes where it is told only when it is not there already", () => {
    expect(positionFor("above", [1, 2, 30], 4)).toEqual([1, 2, 30]);
    expect(positionFor("below", [1, 2, 30], 4)).toEqual([1, 2, -34]);
    expect(positionFor("below", [1, 2, -34], 4)).toEqual([1, 2, -34]);
    expect(positionFor("above", [1, 2, -34], 4)).toEqual([1, 2, 30]);
  });
});

describe("the view from a side", () => {
  it("mirrors the target with the position, so that Below is an exact mirror of Above", () => {
    const above = viewFor("above", [10, -50, 30], [5, 5, 0], 4);
    expect(above).toEqual({ position: [10, -50, 30], target: [5, 5, 0] });
    const below = viewFor("below", [10, -50, 30], [5, 5, 0], 4);
    expect(below).toEqual({ position: [10, -50, -34], target: [5, 5, -4] });
    // The offset of the camera from its target is the mirror of the one above, and back again gives the first view.
    expect(below.position[2] - below.target[2]).toBe(-(30 - 0));
    expect(viewFor("above", below.position, below.target, 4)).toEqual(above);
  });

  it("leaves both where they are when the camera is on that side already", () => {
    expect(viewFor("below", [1, 2, -34], [0, 0, -4], 4)).toEqual({ position: [1, 2, -34], target: [0, 0, -4] });
  });
});
