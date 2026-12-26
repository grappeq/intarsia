import { describe, expect, it } from "vitest";
import type { BarReach, ReachStretch } from "../core/types";
import { reachLayer, reachLine, sentences, reachZones } from "./reachLayer";

const stretch = (from: number, to: number, cuts: number | null, boundBy: ReachStretch["boundBy"] = "housing"): ReachStretch => ({
  from,
  to,
  deepest: cuts,
  cuts,
  boundBy: cuts === null ? null : boundBy,
  toTheAxis: cuts === null ? null : 17,
  why: cuts === null ? "The collet would pass the jaws' tips." : null,
});

const answer = (stretches: ReachStretch[], more: Partial<BarReach> = {}): BarReach => ({
  refused: null,
  axisDepth: 10,
  stickOut: 30,
  least: 10,
  most: 30,
  toTheAxis: 17.04,
  cuttingLength: 25,
  stretches,
  spots: [],
  ...more,
});

/** Tips, beside the jaws, the middle, beside the other jaws, tips: X from 5 on. */
const usual = [stretch(5, 15, null), stretch(15, 25, 3), stretch(25, 75, 8, "axis"), stretch(75, 85, 3), stretch(85, 95, null)];

const line = (reach: BarReach, two = true) => reachLine(reach, two)?.line;

describe("reachZones", () => {
  it("makes one of neighbours said with the same depth, with every bound of them", () => {
    const zones = reachZones([stretch(0, 2, null), stretch(2, 4, null), stretch(4, 6, 8.01, "axis"), stretch(6, 9, 8.04), stretch(9, 10, 7.99)]);
    expect(zones.map((z) => [z.from, z.to, z.cuts])).toEqual([
      [0, 4, null],
      [4, 9, 8],
      [9, 10, 7.9],
    ]);
    expect(zones[1].bounds).toEqual(["axis", "housing"]);
  });
});

describe("reachLayer", () => {
  const frame = { originX: -5, kx: 1, axisY: 0, ky: 1, font: 2 };

  it("shades from the surface down to the depth, and no cut over the whole bar at the tips", () => {
    const layer = reachLayer(answer(usual), frame);
    expect(layer.rects).toEqual([
      { kind: "nocut", x: 0, width: 10, y: -10, height: 20 },
      { kind: "reach", x: 10, width: 10, y: -10, height: 3 },
      { kind: "reach", x: 20, width: 50, y: -10, height: 8 },
      { kind: "reach", x: 70, width: 10, y: -10, height: 3 },
      { kind: "nocut", x: 80, width: 10, y: -10, height: 20 },
    ]);
    expect(layer.lines.map((l) => l.y)).toEqual([-7, -2, -7]);
    expect(layer.labels.map((l) => l.text)).toEqual(["no cut", "3", "8", "3", "no cut"]);
  });

  it("never shades past the axis, and shades nothing where the bit reaches none of the bar", () => {
    const layer = reachLayer(answer([stretch(5, 25, 12, "axis"), stretch(25, 45, 0)]), frame);
    expect(layer.rects).toEqual([{ kind: "reach", x: 0, width: 20, y: -10, height: 10 }]);
    expect(layer.labels.map((l) => l.text)).toEqual(["12", "0"]);
  });

  it("puts words that would meet a line lower, inside the walls", () => {
    const layer = reachLayer(answer([stretch(5, 6, null), stretch(6, 7, 3), stretch(7, 100, 8)]), { ...frame, font: 4 });
    const [nocut, three, eight] = layer.labels;
    expect(nocut.x).toBeCloseTo(7.2);
    expect(three.y).toBeGreaterThan(nocut.y);
    expect(eight.y).toBe(nocut.y);
  });

  it("is nothing without stretches", () => {
    expect(reachLayer(answer([]), frame)).toEqual({ rects: [], lines: [], labels: [] });
  });
});

describe("sentences", () => {
  it("puts one fact to a line and does not break a number", () => {
    expect(sentences("Sticking out 30.5, it cuts 8. Out 17.1 to reach the axis everywhere.")).toEqual(["Sticking out 30.5, it cuts 8.", "Out 17.1 to reach the axis everywhere."]);
  });
});

describe("reachLine", () => {
  it("says the middle, beside the jaws and how far out reaches the axis, never short", () => {
    expect(line(answer(usual))).toBe("Sticking out 30, it cuts 8 in the middle, 3 toward the jaws, no cut beside them. Out 17.1 to reach the axis everywhere.");
  });

  it("says one depth, a depth that is not so split, and none", () => {
    expect(line(answer([stretch(5, 95, 8)]))).toContain("cuts 8 all along.");
    expect(line(answer([stretch(5, 15, 8), stretch(15, 75, 3), stretch(75, 95, 8)]))).toContain("cuts from 3 to 8 along the bar.");
    expect(line(answer([stretch(5, 95, 0)]))).toContain("cuts nothing anywhere.");
    expect(line(answer([stretch(5, 15, 0), stretch(15, 75, 8), stretch(75, 95, 0)]))).toContain("8 in the middle, nothing beside the jaws");
    expect(line(answer([stretch(5, 95, null)]))).toBe("No tool goes anywhere along the bar.");
  });

  it("says one depth as between the jaws, not all along, where the picture has no cut", () => {
    const ends = [stretch(5, 15, null), stretch(15, 85, 8, "axis"), stretch(85, 95, null)];
    expect(line(answer(ends))).toContain("cuts 8 between the jaws, no cut beside them.");
    expect(line(answer(ends, { cuttingLength: null }))).toContain("has room for 8 between the jaws, no cut beside them.");
    expect(line(answer(ends), false)).toContain("cuts 8 between what holds the bar, no cut beside it.");
    expect(line(answer(ends.slice(0, 2)), false)).toContain("cuts 8 past the jaws, no cut beside them.");
    expect(line(answer(ends.slice(1)), false)).toContain("cuts 8 up to the far end, no cut there.");
    expect(line(answer([stretch(5, 30, 8), stretch(30, 40, null), stretch(40, 95, 8)]))).toContain("cuts 8 where it cuts, no cut elsewhere.");
    expect(line(answer([ends[0], stretch(15, 25, 8), stretch(25, 75, 3), stretch(75, 85, 8), ends[2]]))).toContain("cuts from 3 to 8 between the jaws, no cut beside them.");
  });

  it("counts the far end as jaws only with two chucks", () => {
    const tail = answer([stretch(5, 75, 8), stretch(75, 95, 3)]);
    expect(line(tail, false)).toContain("from 3 to 8");
    expect(line(tail, true)).toContain("8 in the middle, 3 beside the jaws");
  });

  it("says so where the cutting edges are what ends the depth", () => {
    const short = answer([stretch(5, 15, 3), stretch(15, 85, 8, "cuttingLength"), stretch(85, 95, 3)], { cuttingLength: 8 });
    expect(line(short)).toBe("Sticking out 30, it cuts 8 in the middle, 3 beside the jaws. Its cutting edges are 8 long. Out 17.1 puts the tip at the axis everywhere, deeper than it cuts.");
  });

  it("does not say a depth is cut where the cutting length is not known", () => {
    expect(line(answer(usual, { cuttingLength: null }))).toBe(
      "Sticking out 30, it has room for 8 in the middle, 3 toward the jaws, no cut beside them. How long its cutting edges are is not known, so nor is how deep it cuts. Out 17.1 to reach the axis everywhere.",
    );
  });

  it.each([
    ["axis", "the axis"],
    ["collet", "the collet"],
    ["housing", "the spindle's housing"],
    ["cuttingLength", "the cutting edges"],
    ["shank", "the shank"],
  ] as const)("names what ends the depth: %s", (by, words) => {
    const said = reachLine(answer([stretch(5, 95, 8, by)]), true)!;
    expect(said.detail).toContain(`What ends the depth: ${words}.`);
    expect(said.line.includes("Its cutting edges are 25 long.")).toBe(by === "cuttingLength");
    expect(said.line.includes("Its shank is wider than the bit.")).toBe(by === "shank");
  });

  it("says how far out the bit is counted, with its length typed and without", () => {
    expect(reachLine(answer(usual), true)!.detail).toContain("Counted with the bit as far out as a file on this bar lets it, over the bar");
    const open = reachLine(answer(usual, { stickOut: null, most: null }), true)!.detail;
    expect(open).toContain("Counted with the bit out as far as each cut needs, over the bar");
    expect(open).not.toContain("a file on this bar");
  });

  it("says where no file lets the bit out far enough", () => {
    expect(line(answer(usual, { toTheAxis: 45, most: 40 }))).toContain("To reach the axis everywhere it must be out 45, and no file lets it out more than 40.");
  });

  it("says the core's refusal short, with all of it in the detail", () => {
    const refused = "How far the chuck's jaws reach as they turn is not known: type the jaws' steps. No step is cut.";
    expect(reachLine(answer(usual, { refused }), true)).toEqual({ line: "How far the chuck's jaws reach as they turn is not known.", detail: refused, refused: true });
    expect(reachLine(answer([], { refused: "The bar is not said." }), true)).toEqual({ line: "The bar is not said.", detail: null, refused: true });
  });

  it("says nothing where the core says nothing", () => {
    expect(reachLine(answer([]), true)).toBeNull();
  });
});
