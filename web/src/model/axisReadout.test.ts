import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { placeWords } from "./axisReadout";

const project = (base: object, machine: object = {}) => ({ base, machine }) as unknown as Project;
const bed = project({ thickness: 40 });
const axis = project({ held: "axis" }, { axis: { jawsFace: 44 } });

describe("the readout under the pointer", () => {
  it("on the bed counts from the drawn stock's corner and top", () => {
    expect(placeWords(bed, { x: 12.34, y: 5, z: 0 }, 60, 40)).toBe("X 12.3   Y 5.0   Z 0, surface");
    expect(placeWords(bed, { x: 12, y: 5.55, z: -2.5 }, 60, 40)).toBe("X 12.0   Y 5.5   Z -2.50");
  });

  it("on the axis counts in the file's frame: X from the headstock's zero, Y and Z from the axis", () => {
    // The zero is jawsFace before the tips at x 0, -44 along the view's x; the axis is at y 30, z -20 of a stock 60 deep and 40 high.
    expect(placeWords(axis, { x: 6, y: 27, z: 0 }, 60, 40)).toBe("X 50.0   Y -3.0   Z 20.00   (zero: headstock, axis)");
    expect(placeWords(axis, { x: -44, y: 30, z: -20 }, 60, 40)).toBe("X 0.0   Y 0.0   Z 0.00   (zero: headstock, axis)");
    expect(placeWords(axis, { x: -44.01, y: 29.99, z: -20.001 }, 60, 40)).toBe("X 0.0   Y 0.0   Z 0.00   (zero: headstock, axis)");
  });

  it("takes the jaws' face the machine has, or its default", () => {
    expect(placeWords(project({ held: "axis" }, { axis: { jawsFace: 40 } }), { x: -15, y: 30, z: -20 }, 60, 40)).toContain("X 25.0 ");
    expect(placeWords(project({ held: "axis" }), { x: -15, y: 30, z: -20 }, 60, 40)).toContain("X 24.4 ");
  });

  it("gives no X where the zero along the bar is not known", () => {
    const words = placeWords(project({ held: "axis", lengthNotSaid: true }), { x: 21, y: 30, z: 0 }, 60, 40);
    expect(words).toBe("X not known   Y 0.0   Z 20.00   (from the axis)");
  });
});
