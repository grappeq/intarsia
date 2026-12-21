import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { thicknessAtStep, thicknessLying } from "./lyingAt";

const side = (stepId: string, rotation: number[][]): StepSide => ({ stepId, side: 1, sideName: "side", face: "top", stretch: 0, lie: null, rotation });
const FIRST = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
/** Stood on its back edge: the stock's depth is its thickness. */
const BACK_UP = [[1, 0, 0], [0, 0, 1], [0, -1, 0]];
/** Stood on its left edge: the stock's width is its thickness. */
const LEFT_UP = [[0, 0, -1], [0, 1, 0], [1, 0, 0]];
const design = { width: 55, height: 35, scale: 2 };

describe("the stock's thickness as the material lies", () => {
  it("is the first lie's for no lie, the first lie and a spin on the bed", () => {
    expect(thicknessLying(null, design, 10)).toBe(10);
    expect(thicknessLying(FIRST, design, 10)).toBe(10);
    expect(thicknessLying([[0, -1, 0], [1, 0, 0], [0, 0, 1]], design, 10)).toBe(10);
  });
  it("is the stock's depth or width, as the drawing is placed on it, with an edge up", () => {
    expect(thicknessLying(BACK_UP, design, 10)).toBe(70);
    expect(thicknessLying(LEFT_UP, design, 10)).toBe(110);
  });
  it("is the first thickness where there is no drawing", () => {
    expect(thicknessLying(BACK_UP, null, 10)).toBe(10);
  });
  it("is read at the step's own side", () => {
    const sides = [side("a", FIRST), side("b", BACK_UP)];
    expect(thicknessAtStep(sides, "a", design, 10)).toBe(10);
    expect(thicknessAtStep(sides, "b", design, 10)).toBe(70);
    expect(thicknessAtStep(sides, "zzz", design, 10)).toBe(10);
    expect(thicknessAtStep([], "b", design, 10)).toBe(10);
  });
});
