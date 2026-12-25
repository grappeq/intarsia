import { describe, expect, it } from "vitest";
import { drawnOnAxisWords, drawnOnEdgeWords, stepWaiting } from "./undersideWaits";

describe("a step on drawn shapes with a side of the bar up", () => {
  const design = { regions: [{ id: 0 }] } as any;
  const step = { id: "a", regionIds: [0] };
  const side = (angle?: number) => [{ stepId: "a", side: 2, face: "back", up: "back", angle }] as any;

  it("is said by the bar's angle, naming no edge", () => {
    const detail = stepWaiting(step, design, side(90))?.detail;
    expect(detail).toBe(drawnOnAxisWords(90));
    expect(detail).not.toContain("edge");
  });

  it("is said as before on the bed", () => {
    expect(stepWaiting(step, design, side())?.detail).toBe(drawnOnEdgeWords("back"));
  });
});
