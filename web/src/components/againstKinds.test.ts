// The colours the key lists, and when it may say that nothing is cut into the part.

import { describe, expect, it } from "vitest";
import type { PartChecked } from "../core/types";
import { AGAINST_BITS } from "../model/maps";
import { SMALLEST, thinAgainst } from "./against";
import { checkedWhole, kindsShown, type ShownMaps } from "./againstKinds";

const map = (diff: number[], bits: number[] = diff.map(() => 0)) => thinAgainst(diff, bits, diff.length, 1, 1)!;
const flat = (top: number[] | null, below: number[] | null = null, needsBelow = false): ShownMaps => ({ top: top && map(top), below: below && map(below), needsBelow });
const kinds = (maps: ShownMaps, checked = true) => {
  const { present, none } = kindsShown(maps, checked);
  return { present: [...present].sort(), none };
};

describe("the colours in the picture", () => {
  it("are those of its cells, and NaN and nothing give none", () => {
    expect(kinds(flat([NaN, 0, 0.3]))).toEqual({ present: ["left"], none: true });
    expect(kinds(flat([NaN, 0]))).toEqual({ present: [], none: true });
  });

  it("go by the byte as the colouring does", () => {
    const maps = { top: map([0.2, -0.2], [AGAINST_BITS.sloped, AGAINST_BITS.drawn]), below: null, needsBelow: false };
    expect(kinds(maps)).toEqual({ present: ["drawn", "sloped"], none: false });
  });

  it("include a difference right at the smallest said, and a cut under it, which is coloured too", () => {
    expect(kinds(flat([-SMALLEST]))).toEqual({ present: ["fault"], none: false });
    expect(kinds(flat([-SMALLEST / 10]))).toEqual({ present: ["fault"], none: false });
    expect(kinds(flat([SMALLEST]))).toEqual({ present: ["left"], none: true });
  });

  it("include a cut on the face underneath alone", () => {
    expect(kinds(flat([0.3], [NaN, -1], true))).toEqual({ present: ["fault", "left"], none: false });
  });

  it("include a fault that thinning put among other cells", () => {
    const top = thinAgainst([0.5, 0.5, -0.1, -0.4], [0, 0, 0, AGAINST_BITS.drawn], 4, 1, 4)!;
    expect(kinds({ top, below: null, needsBelow: false })).toEqual({ present: ["fault"], none: false });
  });
});

describe("cut into the part: none", () => {
  it("is not said where a map the view has to show is missing", () => {
    expect(kinds(flat([0.3], null, true)).none).toBe(false);
    expect(kinds(flat(null, [0.3], true)).none).toBe(false);
    expect(kinds(flat([0.3], [0.3], true)).none).toBe(true);
    // A map shorter than the grid gives none at all.
    expect(kinds({ top: thinAgainst([0.3], [], 2, 1, 1), below: null, needsBelow: false }).none).toBe(false);
  });

  it("is not said where no cell was held against a part", () => {
    expect(kinds(flat([NaN, NaN]))).toEqual({ present: [], none: false });
  });

  it("is not said beside a cut made as drawn", () => {
    const maps = { top: map([0.2, -3], [0, AGAINST_BITS.drawn]), below: null, needsBelow: false };
    expect(kinds(maps)).toEqual({ present: ["drawn", "left"], none: false });
  });

  it("is not said without the word that every cut was checked", () => {
    expect(kinds(flat([0.3]), false).none).toBe(false);
  });

  it("is read off the whole of a turned bar", () => {
    const bar = (against: number[]): ShownMaps => ({ round: { against: new Float32Array(against), columns: 2, rows: 3 } });
    expect(kinds(bar([NaN, 0.2, 0, NaN, NaN, NaN]))).toEqual({ present: ["left"], none: true });
    expect(kinds(bar([0.2, 0.2, 0.2, 0.2, 0.2, -0.3]))).toEqual({ present: ["fault", "left"], none: false });
    expect(kinds(bar([0.2, 0.2])).none).toBe(false);
    expect(kinds(bar([])).none).toBe(false);
  });
});

describe("whether every cut was checked", () => {
  const part = (more: Partial<PartChecked> = {}) => ({ model: 1, cells: 9, unchecked: null, tied: null, drawn: null, ...more }) as PartChecked;
  const found = { most: 1, at: [0, 0] as [number, number], area: 1, cells: 1, stepId: "s" };

  it("is so for parts checked with nothing left out and nothing cut into them", () => {
    expect(checkedWhole([part(), part()])).toBe(true);
  });

  it("is not so without parts, or with anything unchecked or cut into", () => {
    expect(checkedWhole(undefined)).toBe(false);
    expect(checkedWhole([])).toBe(false);
    const bad: Partial<PartChecked>[] = [
      { unchecked: "Its file is not here." },
      { cells: 0 },
      { drawn: found },
      { drawnRound: { most: 1, along: 0, round: 0, area: 1, stepId: "s" } },
      { sides: [{ side: 2, sideName: "side 2", face: null, tied: null, drawn: found }] },
      { notCheckedOn: [2] },
      { notCheckedRoundSteps: ["l"] },
      { tied: found },
      { faced: found },
      { tiedRound: { most: 1, along: 0, round: 0, area: 1, stepId: "s" } },
      { sides: [{ side: 2, sideName: "side 2", face: null, tied: null, drawn: null, notChecked: true }] },
      { sides: [{ side: 2, sideName: "side 2", face: null, tied: found, drawn: null }] },
    ];
    for (const more of bad) expect(checkedWhole([part(), part(more)]), JSON.stringify(more)).toBe(false);
  });
});
