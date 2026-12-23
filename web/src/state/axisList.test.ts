import { describe, expect, it } from "vitest";
import type { Step, StepSide, StockTimeline } from "../core/types";
import { axisFileLine } from "./axisList";
import { sideHeadings, tailHeading, type SideShown } from "./turn";
import { turnLine } from "./turnLine";

const pocket = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "pocket" } }) as unknown as Step;
const turn = (id: string, to: number): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", to } }) as Step;
const side = (stepId: string, n: number, angle: number, extra: Partial<SideShown> = {}): SideShown =>
  ({ stepId, side: n, sideName: `side ${n}`, stretch: n - 1, angle, lie: null, rotation: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], bar: "rectangular", ...extra }) as unknown as SideShown;

const words = (h: { name: string; lie: string; size: string | null; origin: string } | null) => h && [h.name, h.lie, h.size, h.origin];

describe("the headings of a list on the 4th axis", () => {
  const steps = [pocket("p"), turn("t1", 90), pocket("d"), turn("t2", 180), pocket("e")];
  const sides = [side("p", 1, 0), side("t1", 2, 90), side("d", 2, 90), side("t2", 3, 180), side("e", 3, 180)];
  // Long 200, deep 40, thick 60: as it first lay.
  const stock: [number, number, number] = [200, 60, 40];

  it("says the origin once, and each later side's face up and size", () => {
    expect(sideHeadings(steps, sides, "bottom left, top", stock).map(words)).toEqual([
      ["Side 1", "as it first lay", null, "chuck end, on the axis"],
      null,
      ["Side 2", "back face up", "200 × 40, 60 tall", ""],
      null,
      ["Side 3", "face first underneath up", "200 × 60, 40 tall", ""],
    ]);
  });

  it("says the angle of a round bar", () => {
    const round = sides.map((s) => ({ ...s, bar: "round" as const }));
    const heads = sideHeadings(steps, round, "", [200, 50, 50]).map(words);
    expect(heads[0]).toEqual(["Side 1", "as it first lay", null, "chuck end, on the axis"]);
    expect(heads[2]).toEqual(["Side 2", "at 90°", "200 long, 50 across", ""]);
    expect(heads[4]).toEqual(["Side 3", "at 180°", "200 long, 50 across", ""]);
  });

  it("says the front face at 270 and as it first lay back at 0", () => {
    const list = [turn("a", 270), pocket("p"), turn("b", 0)];
    const said = [side("a", 2, 270), side("p", 2, 270), side("b", 3, 0)];
    expect(sideHeadings(list, said, "", stock).map(words)).toEqual([
      ["Side 1", "as it first lay", null, "chuck end, on the axis"],
      ["Side 2", "front face up", "200 × 40, 60 tall", ""],
      null,
    ]);
    expect(words(tailHeading(list, said, "", stock))).toEqual(["Side 3", "as it first lay", "200 × 60, 40 tall", ""]);
  });

  it("leaves a turn by hand's heading as it was", () => {
    const bed = sides.map(({ angle: _angle, bar: _bar, ...s }) => s as StepSide);
    expect(sideHeadings(steps, bed, "bottom left, top", stock)[0]?.origin).toBe("bottom left, top");
  });

  it("words a turn's row as on the axis", () => {
    expect(turnLine({ to: 90 })).toBe("On the axis, to 90°");
  });
});

describe("the line under the list", () => {
  const cut = (stepId: string, n: number | null) => ({ stepId, file: n === null ? null : 0, stats: n === null ? null : {}, side: { side: n ?? 1 } });
  const result = (sides: (number | null)[], files: unknown[] = [{ built: { fileName: "Bar-01-stock.cnc" }, complete: true, errors: [] }]) =>
    ({ steps: sides.map((n, i) => cut(String(i), n)), files }) as unknown as StockTimeline;

  it("says how many sides the one file holds, not counting the turns", () => {
    expect(axisFileLine(result([1, null, 2, null, 3]))).toBe("One file for all three sides: Bar-01-stock.cnc");
    expect(axisFileLine(result([1, null, 2, null]))).toBe("One file for both sides: Bar-01-stock.cnc");
  });

  it("says nothing of one side, and nothing where the file is not one to cut with", () => {
    expect(axisFileLine(result([1, null]))).toBeNull();
    expect(axisFileLine(result([1, 2], []))).toBeNull();
    expect(axisFileLine(result([1, 2], [{ built: { fileName: "a.cnc" }, complete: false, errors: [] }]))).toBeNull();
    expect(axisFileLine(result([1, 2], [{ built: null, complete: true, errors: ["no"] }]))).toBeNull();
  });

  it("says it where there is more than one file", () => {
    const file = (fileName: string) => ({ built: { fileName }, complete: true, errors: [] });
    expect(axisFileLine(result([1, 2], [file("a.cnc"), file("b.cnc")]))).toBe("2 files for both sides: a.cnc, b.cnc");
  });
});
