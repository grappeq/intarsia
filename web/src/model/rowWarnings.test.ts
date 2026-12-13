import { describe, expect, it } from "vitest";
import { edgeHeld, intoPartWarning, reachOf, reachWarning, rowWarnings, woodWarning } from "./rowWarnings";

describe("the warning that wood still stands", () => {
  it("is said where a start lies below the top of the wood, with the number that mends it", () => {
    expect(woodWarning(5, 3)).toEqual({ text: "Material still stands here from 3 mm", fix: { label: "Start at 3", end: "start", value: 3 } });
    expect(woodWarning(3.4, 3.25)?.fix?.value).toBe(3.25);
  });

  it("is not said at the wood, above it, within a hair of it, or where the wood is not known", () => {
    expect(woodWarning(3, 3)).toBeNull();
    expect(woodWarning(1, 3)).toBeNull();
    expect(woodWarning(3.004, 3)).toBeNull();
    expect(woodWarning(5, null)).toBeNull();
    expect(woodWarning(5, undefined)).toBeNull();
    expect(woodWarning(5, Number.NaN)).toBeNull();
  });
});

describe("the warning that a bit is too short", () => {
  it("is said where the end is below where the cutting edges reach from the wood beside, with the end that mends it", () => {
    expect(reachOf(3, 12)).toBe(15);
    expect(reachWarning(18, 3, 12)).toEqual({ text: "Too deep for this bit: it reaches 15 mm here", fix: { label: "Stop at 15", end: "depth", value: 15 } });
  });

  it("is not said within the reach, or where the wood or the bit's edge is not known", () => {
    expect(reachWarning(15, 3, 12)).toBeNull();
    expect(reachWarning(15.004, 3, 12)).toBeNull();
    expect(reachWarning(18, null, 12)).toBeNull();
    expect(reachWarning(18, 3, null)).toBeNull();
    expect(reachWarning(18, 3, 0)).toBeNull();
  });
});

describe("the cutting edges a step is held to", () => {
  const mill = { kind: "flat_end" as const, fluteLength: 28 };
  it("are those of a pocket's or a contour's end mill", () => {
    expect(edgeHeld("pocket", mill)).toBe(28);
    expect(edgeHeld("contour", mill)).toBe(28);
  });

  it("are not known for a V-bit, another step, no tool, or a mill whose edges are not measured", () => {
    expect(edgeHeld("contour", { kind: "v_bit", fluteLength: 6 })).toBeNull();
    expect(edgeHeld("drill", mill)).toBeNull();
    expect(edgeHeld("contour", undefined)).toBeNull();
    expect(edgeHeld("contour", { kind: "flat_end", fluteLength: 0 })).toBeNull();
  });
});

describe("the warning that a depth goes into the part", () => {
  it("says how far, to the thousandth, and is silent at or short of the floor", () => {
    expect(intoPartWarning(23.5, 22.75)).toEqual({ text: "0.75 mm into the part" });
    expect(intoPartWarning(22.75, 22.75)).toBeNull();
    expect(intoPartWarning(20, 22.75)).toBeNull();
    expect(intoPartWarning(20, null)).toBeNull();
  });
});

describe("the warnings of a row of several shapes", () => {
  const m = (start: number, end: number, woodTop: number | null, reachFrom: number | null, partEnd: number | null = null) => ({ start, end, wood: { woodTop, reachFrom }, partEnd, through: false });

  it("name the worst of the members, so that one button mends them all", () => {
    const out = rowWarnings([m(5, 18, 3, 3), m(5, 18, 2.5, 2.5)], 12, true, false);
    expect(out.map((w) => w.fix?.label)).toEqual(["Start at 2.5", "Stop at 14.5"]);
  });

  it("warn of wood for a typed start only, and of the part for a typed end only", () => {
    expect(rowWarnings([m(5, 10, 3, 3, 8)], null, false, false)).toEqual([]);
    expect(rowWarnings([m(5, 10, 3, 3, 8)], null, true, true).map((w) => w.text)).toEqual(["Material still stands here from 3 mm", "2 mm into the part"]);
  });

  it("say of a cut right through how far the bit reaches and how far through is, with no button, and nothing of the part", () => {
    const through = (reachFrom: number) => ({ ...m(0, 28.4, 0, reachFrom, 28), through: true });
    expect(rowWarnings([through(0)], 28, false, true)).toEqual([{ text: "Too deep for this bit: it reaches 28 mm here, and through is 28.4 mm" }]);
    // The stock faced by 3 mm: the bit reaches from there.
    expect(rowWarnings([through(3)], 28, false, true)).toEqual([]);
    expect(rowWarnings([through(3), through(0.2)], 28, false, true).map((w) => w.text)).toEqual(["Too deep for this bit: it reaches 28.2 mm here, and through is 28.4 mm"]);
  });

  it("say the highest wood of them all, also where it is glued in above the surface and nothing mends it", () => {
    expect(rowWarnings([m(5, 10, -1.2, 0), m(5, 10, 3, 3)], null, true, false).map((w) => w.text)).toEqual(["Material stands 1.2 mm above the surface here"]);
  });
});

describe("wood that stands above the surface, as something glued in does", () => {
  it("is worded as standing above it, with no button, for no start is above the surface", () => {
    expect(woodWarning(0, -2)).toEqual({ text: "Material stands 2 mm above the surface here" });
    expect(woodWarning(0, -0.001)).toBeNull();
  });
  it("makes the bit's reach longer by what stands above", () => {
    expect(reachWarning(14, -2, 12)?.text).toBe("Too deep for this bit: it reaches 10 mm here");
  });
});
