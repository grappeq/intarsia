import { describe, expect, it } from "vitest";
import { RIDGE_DEFAULT, ballStepoverForRidge, ballWidthForRidge, hasRidge, newRowStepover, ridgeShown, stepoverOfRidge } from "./ridge";

describe("a ball end mill's ridge", () => {
  it("is for a ball end mill's rows alone", () => {
    expect((["ball_end", "flat_end", "v_bit", "corner_round", "drill", "thread_mill"] as const).map((kind) => hasRidge({ kind }))).toEqual([true, false, false, false, false, false]);
  });

  it("is shown to three figures, so that what was typed comes back as typed", () => {
    expect(ridgeShown(0.0100003)).toBe(0.01);
    expect(ridgeShown(0.00834567)).toBe(0.00835);
    expect(ridgeShown(0.008)).toBe(0.008);
    expect(ridgeShown(0)).toBe(0);
    for (const bad of [null, undefined, NaN, Infinity, -0.1]) expect(ridgeShown(bad), String(bad)).toBeUndefined();
  });

  it("gives the stepover for a ridge to four decimals, rounded down, and no wider than the tool", () => {
    // Ø3: the width cut 0.01 deep is 2 * sqrt(0.01 * 2.99) = 0.3458...
    expect(stepoverOfRidge(0.34583, 3)).toBe(0.3458);
    expect(stepoverOfRidge(0.3458, 3)).toBe(0.3458);
    expect(stepoverOfRidge(5, 3)).toBe(3);
    expect(stepoverOfRidge(0, 3)).toBeUndefined();
    expect(stepoverOfRidge(0.00004, 3)).toBeUndefined();
    for (const bad of [null, undefined, NaN, Infinity]) expect(stepoverOfRidge(bad, 3), String(bad)).toBeUndefined();
  });

  it("starts a ball's new row from the 0.01 mm ridge, and the others as they were", () => {
    expect(RIDGE_DEFAULT).toBe(0.01);
    expect(newRowStepover("ball_end", 3)).toBe(0.3458);
    expect(newRowStepover("flat_end", 6)).toBe(2.4);
    expect(newRowStepover("flat_end", 6)).toBe(2.4);
    expect(newRowStepover("v_bit", 6)).toBe(0.2);
    expect(newRowStepover("corner_round", 6)).toBe(0.5);
    expect(newRowStepover("drill", 3)).toBe(1.2);
  });
});

// The page's sums for a ball, held to the numbers the core's `stepover_for_scallop` gives (tools.rs, `a_balls_scallop_and_the_stepover_that_leaves_it`).
describe("a ball's stepover for a ridge, as the core works it out", () => {
  it("is 2 sqrt(h (2R - h)): 0.345832 mm for a 0.01 mm ridge on a Ø3 ball", () => {
    expect(ballWidthForRidge(3, 0.01)).toBeCloseTo(0.345_832, 6);
    expect(ballWidthForRidge(3, 0.01)).toBeCloseTo(2 * Math.sqrt(0.01 * 2.99), 12);
    expect(ballStepoverForRidge(3, 0.01)).toBe(0.3458);
    expect(ballStepoverForRidge(6, 0.01)).toBe(Math.floor(2 * Math.sqrt(0.01 * 5.99) * 10000) / 10000);
  });

  it("is the whole diameter for a ridge as high as the radius or more, and nothing at 0 or for no number", () => {
    expect(ballWidthForRidge(3, 1.5)).toBe(3);
    expect(ballWidthForRidge(3, 3)).toBe(3);
    expect(ballWidthForRidge(3, 0)).toBe(0);
    expect(ballStepoverForRidge(3, 0)).toBeUndefined();
    for (const bad of [-0.01, NaN, Infinity]) expect(ballWidthForRidge(3, bad), String(bad)).toBeUndefined();
    expect(ballWidthForRidge(0, 0.01)).toBeUndefined();
  });

  it("goes back to the ridge it leaves: the stepover of a ridge leaves no more than that ridge", () => {
    for (const d of [1, 3.175, 6]) {
      for (const h of [0.001, 0.01, 0.05, 0.2]) {
        const s = ballStepoverForRidge(d, h) as number;
        const left = d / 2 - Math.sqrt((d / 2) ** 2 - (s / 2) ** 2);
        expect(left).toBeLessThanOrEqual(h + 1e-12);
        expect(left).toBeGreaterThan(h * 0.9);
      }
    }
  });
});
