import { describe, expect, it } from "vitest";
import { angleOfKey, shapeAtAngle } from "./shapeFaces";
import { saidOfStep } from "./slant";

describe("the angle of a shape's key", () => {
  it("is read from a key of a direction alone", () => {
    expect(angleOfKey("a30:area@1.00,2.00,3.00/up+z,0,0,4.5,-7.794")).toBe(30);
    expect(angleOfKey("a22.5:hole@1.00,2.00,3.00")).toBe(22.5);
    for (const key of ["area@1.00,2.00,3.00", "bottom:area@1.00,2.00,3.00", "a:area@1.00,2.00,3.00", "a1.2.3:area@1.00,2.00,3.00"]) expect(angleOfKey(key)).toBeNull();
  });
});

describe("the shapes of the angle the bar is at", () => {
  const of = (key: string) => ({ key });
  it("are those of that very angle at a slant, and never drawn ones", () => {
    expect(shapeAtAngle(of("a30:area@1,2,3"), 390)).toBe(true);
    expect(shapeAtAngle(of("a30:area@1,2,3"), 30.001)).toBe(false);
    expect(shapeAtAngle(of("area@1,2,3"), 30)).toBe(false);
    expect(shapeAtAngle(undefined, 30)).toBe(false);
  });

  it("are the face's at a quarter angle, not those marked with the angle", () => {
    for (const [angle, mark] of [[0, ""], [90, "back:"], [180, "bottom:"], [270, "front:"]] as const) {
      expect(shapeAtAngle(of(`${mark}area@1,2,3`), angle)).toBe(true);
      expect(shapeAtAngle(of(`a${angle}:area@1,2,3`), angle)).toBe(false);
    }
    expect(shapeAtAngle(undefined, 0)).toBe(true);
    expect(shapeAtAngle(undefined, 90)).toBe(false);
  });
});

describe("what the core says of a step's angle and size", () => {
  it("is taken whole or not at all, and none is worked out", () => {
    expect(saidOfStep({ face: null, angle: 30, size: [70, 53, 48] })).toEqual({ angle: 30, slant: true, size: [70, 53, 48] });
    expect(saidOfStep({ face: null, angle: 30, size: [0, 0, 48] })).toEqual({ angle: 30, slant: true, size: null });
    expect(saidOfStep({ face: "back", angle: 90 })).toEqual({ angle: 90, slant: false, size: null });
    expect(saidOfStep({ face: "top", size: [70, 44, 30] })).toEqual({ angle: null, slant: false, size: [70, 44, 30] });
    expect(saidOfStep(undefined)).toEqual({ angle: null, slant: false, size: null });
  });
});
