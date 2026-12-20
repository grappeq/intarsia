import { describe, expect, it } from "vitest";
import { drawOrder } from "./drawOrder";

const s = (id: number, area: number, kind?: string, part = 1, depth = 0) => ({ id, area, depth, part, feature: kind ? { kind } : undefined }) as { id: number; area: number; depth: number; part: number; feature?: { kind: "edge" } };
const ids = (list: { id: number }[]) => list.map((x) => x.id);

describe("the order shapes are drawn in", () => {
  it("is the largest first within a layer, the bottom layer first", () => {
    expect(ids(drawOrder([s(1, 5), s(2, 9), s(3, 1, undefined, 1, 1)]))).toEqual([3, 2, 1]);
  });

  it("draws a bevel after the slope of its faces, though it is the larger", () => {
    expect(ids(drawOrder([s(1, 100, "outline"), s(2, 99.9, "edge"), s(3, 99.5, "surface"), s(4, 10, "area")]))).toEqual([1, 3, 2, 4]);
  });

  it("leaves an edge where it is when no slope of its part comes after it, and slopes of another part or layer alone", () => {
    expect(ids(drawOrder([s(1, 100, "edge"), s(2, 50, "surface", 2), s(3, 40, "surface", 1, 1)]))).toEqual([3, 1, 2]);
  });
});
