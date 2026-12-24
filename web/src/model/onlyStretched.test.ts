import { describe, expect, it } from "vitest";
import { onlyStretched } from "./onlyStretched";

type Ring = [number, number][];
const box: Ring = [[10, 20], [42, 20], [42, 40], [10, 40]];
const hole: Ring = [[12, 22], [14, 22], [14, 30]];
const each = (rings: Ring[], f: (p: [number, number]) => [number, number]): Ring[] => rings.map((ring) => ring.map(f));
const turned = (degrees: number) => {
  const [sin, cos] = [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)];
  return ([x, y]: [number, number]): [number, number] => [x * cos - y * sin, x * sin + y * cos];
};

describe("outlines only stretched", () => {
  it("are those moved, scaled evenly or not, and back", () => {
    const was = [box, hole];
    const now = each(was, ([x, y]) => [x * 3 - 7, y * 0.4 + 100]);
    expect(onlyStretched(was, was)).toBe(true);
    expect(onlyStretched(was, now)).toBe(true);
    expect(onlyStretched(now, was)).toBe(true);
  });

  it("are not those turned, by a right angle either, mirrored or drawn otherwise", () => {
    const was = [box, hole];
    for (const degrees of [0.5, 30, 90, 180]) expect(onlyStretched(was, each(was, turned(degrees))), `${degrees}`).toBe(false);
    expect(onlyStretched([box], each([box], turned(90)))).toBe(false);
    expect(onlyStretched(was, each(was, ([x, y]) => [-x, y]))).toBe(false);
    expect(onlyStretched(was, [box])).toBe(false);
    expect(onlyStretched(was, [box, each([hole], ([x, y]) => [x + 1, y])[0]])).toBe(false);
  });

  it("holds for a straight line, which has no height", () => {
    const line: Ring = [[0, 5], [10, 5]];
    expect(onlyStretched([line], [[[3, 5], [43, 5]]])).toBe(true);
    expect(onlyStretched([line], [[[0, 0], [7, 7]]])).toBe(false);
  });
});
