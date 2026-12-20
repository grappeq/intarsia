import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { lieAt, partsAtStep, sizeOfStock } from "./lyingAt";
import type { Shown } from "./shown";

const side = (stepId: string, rotation: number[][]): StepSide => ({ stepId, side: 1, sideName: "side", face: "top", stretch: 0, lie: null, rotation });
const first = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
const aboutY = [[-1, 0, 0], [0, 1, 0], [0, 0, -1]];
const part: Shown = { id: 1, triangles: new Float32Array([0, 0, 0, 10, 0, 0, 0, 5, 2]), at: [10, 20, 0] };
const size = sizeOfStock({ width: 100, height: 60, scale: 1 }, 10);

describe("the parts at a step", () => {
  const sides = [side("a", first), side("b", aboutY)];
  it("are as they are for a step of the first lie, and for one the sides do not name", () => {
    const parts = [part];
    expect(partsAtStep(parts, sides, "a", size)).toBe(parts);
    expect(partsAtStep(parts, sides, "zzz", size)).toBe(parts);
    expect(partsAtStep(parts, [], "a", size)).toBe(parts);
    expect(partsAtStep(parts, sides, null, size)).toBe(parts);
  });
  it("are turned with the material for a step after a turn about Y", () => {
    const [turned] = partsAtStep([part], sides, "b", size);
    expect(turned.at).toEqual([0, 0, 0]);
    // A point (10, 20, 0) of the first lie lies at (100 - 10, 20, 10 - 0).
    expect(Array.from(turned.triangles.slice(0, 3))).toEqual([90, 20, 10]);
    expect(Array.from(turned.triangles.slice(3, 6))).toEqual([80, 20, 10]);
  });
  it("tell the lie of a step", () => {
    expect(lieAt(sides, "a")).not.toBe(lieAt(sides, "b"));
    expect(lieAt(sides, "zzz")).toBe("");
  });
});
