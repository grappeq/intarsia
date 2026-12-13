import { describe, expect, it } from "vitest";
import { RIDGE_DEFAULT, hasRidge, newRowStepover, ridgeShown, stepoverOfRidge } from "./ridge";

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
    expect(newRowStepover("ball_end", 3, 0.34583)).toBe(0.3458);
    // Not worked out (the core did not answer): a share of the diameter, as before.
    expect(newRowStepover("ball_end", 3, null)).toBe(1.2);
    expect(newRowStepover("flat_end", 6)).toBe(2.4);
    expect(newRowStepover("flat_end", 6, 0.3)).toBe(2.4);
    expect(newRowStepover("v_bit", 6)).toBe(0.2);
    expect(newRowStepover("corner_round", 6)).toBe(0.5);
    expect(newRowStepover("drill", 3)).toBe(1.2);
  });
});
