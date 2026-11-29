import { describe, expect, it } from "vitest";
import { byHandFacing, facingDepthMin } from "./facingNumbers";

describe("the least depth a facing can be given", () => {
  it("is the surface when the cut starts below it by hand", () => {
    expect(facingDepthMin(false, null, 2, 0)).toBe(0);
  });

  it("is the top of the wood typed as standing above the surface", () => {
    expect(facingDepthMin(false, null, 0, 1.5)).toBe(-1.5);
    expect(facingDepthMin(false, null, 0, 0)).toBe(0);
    // A file written elsewhere may have both: the core still holds the depth to the wood above.
    expect(facingDepthMin(false, null, 2, 1.5)).toBe(-1.5);
  });

  it("is the height the list gives, and open while that is unknown or beside a start", () => {
    expect(facingDepthMin(true, 2, 0, 2)).toBe(-2);
    expect(facingDepthMin(true, null, 0, 0)).toBe(-Infinity);
    expect(facingDepthMin(true, 2, 1, 2)).toBe(-Infinity);
  });
});

describe("a facing taken off the list's height", () => {
  it("holds a depth to the rounded height", () => {
    expect(byHandFacing(7.333, -7.333)).toEqual({ above: 7.33, depth: -7.33 });
  });

  it("leaves a depth that is within it", () => {
    expect(byHandFacing(2, -1)).toEqual({ above: 2, depth: -1 });
    expect(byHandFacing(2, 3)).toEqual({ above: 2, depth: 3 });
    expect(byHandFacing(0, -1)).toEqual({ above: 0, depth: 0 });
  });
});
