import { describe, expect, it } from "vitest";
import { scrolledTo } from "./barView";
import { teethOf, type TeethIn } from "./barTeeth";

const M6: TeethIn = { crest: 3, root: 2.386, peg: 3, pitch: 1, from: 76, to: 88, beyond: { from: 5, to: 0 }, vee: { angle: 60, tip: 0.1, diameter: 6 } };

describe("the teeth of a thread on the bar", () => {
  it("draws the body and the cutter, and says what stands at each end that is shown", () => {
    const teeth = teethOf(M6)!;
    expect(teeth.body.startsWith("M")).toBe(true);
    expect(teeth.cutter).not.toBeNull();
    // By the shoulder, at the start, of a long thread: the open end is not in the picture.
    expect(teeth.labels.map((l) => l.text)).toEqual(["Shoulder"]);
    expect(teethOf({ ...M6, to: 80 })!.labels.map((l) => l.text)).toEqual(["Shoulder", "Open end"]);
    // The open end's stands over the teeth, clear of them and of the cutter by the shoulder.
    expect(teethOf({ ...M6, to: 80 })!.labels.map((l) => l.y)).toEqual([146, 14]);
  });

  it("draws the cutter in the turn where it first comes down beside the shoulder", () => {
    const at = (down: [number, number] | null) => teethOf({ ...M6, down })!.cutter!.split(/[ML]/)[1].split(" ")[0];
    expect(Number(at([78, 88]))).toBeGreaterThan(Number(at(null)));
  });

  it("is nothing without a depth, a length or a pitch, and has no cutter without one", () => {
    expect(teethOf({ ...M6, root: 3 })).toBeNull();
    expect(teethOf({ ...M6, to: 76 })).toBeNull();
    expect(teethOf({ ...M6, pitch: 0 })).toBeNull();
    expect(teethOf({ ...M6, vee: null })!.cutter).toBeNull();
  });
});

describe("the list of pegs", () => {
  it("is scrolled no further than the chosen row needs", () => {
    expect(scrolledTo(0, 260, 100, 56)).toBe(0);
    expect(scrolledTo(0, 260, 600, 56)).toBe(396);
    expect(scrolledTo(400, 260, 62, 56)).toBe(62);
  });
});
