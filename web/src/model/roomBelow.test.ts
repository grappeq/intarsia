import { describe, expect, it } from "vitest";
import type { PlacedModel } from "../core/types";
import { belowFault, mostPercent } from "./roomBelow";

/** 10 high, its top level with the top of a stock 38 thick. */
const plate: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "plate.step", up: "+z", at: [0, 0], size: [40, 30, 10], lift: 28 };

describe("how large a part off the bottom may be made", () => {
  it("is less than what reaches the bottom, the exact fit left out", () => {
    expect(mostPercent(plate, 38)).toBe(379);
    expect(belowFault(plate, 3.79, 38)).toBeNull();
    for (const scale of [3.8, 4, 10]) expect(belowFault(plate, scale, 38)).toBe("Up to 379%: larger reaches the stock's bottom");
    // About its middle, 33 up.
    expect(mostPercent(plate, 33)).toBe(659);
  });

  it("is counted on from the size it has", () => {
    const half = { ...plate, scale: 0.5, size: [20, 15, 5] as [number, number, number], lift: 33 };
    expect(mostPercent(half, 38)).toBe(379);
    expect(belowFault(half, 3.8, 38)).not.toBeNull();
  });

  it("has no end for one on the bottom, and for one that grows from its bottom", () => {
    expect([mostPercent({ ...plate, lift: 0 }, 10), mostPercent(plate, 28)]).toEqual([Infinity, Infinity]);
    expect([belowFault({ ...plate, lift: undefined }, 10, 10), belowFault(plate, 10, 28)]).toEqual([null, null]);
  });

  it("never keeps one from being made smaller, however low it lies", () => {
    const low = { ...plate, lift: 0.0005 };
    expect(belowFault(low, 0.99, 10.0005)).toBeNull();
    expect(belowFault(low, 1.01, 10.0005)).toBe("Larger reaches the stock's bottom");
    expect(mostPercent(low, 10.0005)).toBe(100);
  });
});
