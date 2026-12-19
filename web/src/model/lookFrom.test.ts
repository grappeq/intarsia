import { describe, expect, it } from "vitest";
import { middleOf, mirroredHeight, mirroredPosition, positionFor, sideOfCamera } from "./lookFrom";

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
