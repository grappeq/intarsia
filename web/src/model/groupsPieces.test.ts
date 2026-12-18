// The rows of the depth table for a floor that is kept as pieces: the floor C, and its notches C1 to C14 at the same depth.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Feature, FlatArea, LevelCut, Ring, ShapeCut } from "../core/types";
import { newProject, newStep } from "../state/model";
import { groupsOf, letterWords, membersOf, whichWords } from "./groups";
import { levelsNamed } from "./cuts";
import { endTyped, withEnd } from "./depths";
import { chooseLevel, type Levels } from "./levels";
import { tieOf, withTie } from "./tie";

const setup = newProject().setup;
const rect = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const feature = (extra: Partial<Feature> = {}): Feature => ({ model: 1, key: "k", kind: "area", floor: 7, ...extra });

/** A floor 96 x 12 mm and 14 notches of 3 x 5 mm on its long sides, all at the same floor: pieces of one area. */
const WHOLE = "area@floor";
const floorKey = `${WHOLE}/p@48,6`;
const notchKey = (n: number) => `${WHOLE}/p@${n},${n % 2 ? -2 : 14}`;
const NOTCHES = Array.from({ length: 14 }, (_, i) => i + 1);
const AREAS: FlatArea[] = [
  { key: "area@top", outer: rect(0, 0, 100, 20), floor: 28 },
  { key: floorKey, outer: rect(2, 4, 98, 16), top: 28, floor: 24 },
  ...NOTCHES.map((n) => ({ key: notchKey(n), outer: rect(n * 6, n % 2 ? -1 : 16, n * 6 + 3, n % 2 ? 4 : 21), top: 28, floor: 24 })),
];
const design: Design = {
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  regions: [{ id: 13, outer: rect(0, 0, 100, 20), holes: [], feature: feature({ kind: "outline", floor: 0, areas: AREAS }) }],
  layers: [],
};
const level = (key: string, letter: string, extra: Partial<LevelCut> = {}): LevelCut => ({ key, letter, start: 0, depth: 4, through: false, recorded: [0, 4], ...extra });
const cuts = (): ShapeCut[] => {
  const levels = [level(floorKey, "C"), ...NOTCHES.map((n) => level(notchKey(n), `C${n}`))];
  return [{ shape: 13, start: 0, depth: 4, through: false, levels }];
};
const rowsOf = (open: string[] = [], c = cuts()) =>
  groupsOf(membersOf(c, { step: withTie(newStep("pocket", [13], [], setup), {}), design, thickness: 28, rest: false, wood: null }).members, new Set(open));

describe("the rows of a floor kept as pieces", () => {
  it("has the floor as Level C and the alike notches in one row, C1 to C14", () => {
    const rows = rowsOf();
    expect(rows.map((r) => [r.name, r.which])).toEqual([["Level C", "C"], ["14 levels", "C1 to C14"]]);
  });

  it("opens the notches into a row each, every one with its own From and To", () => {
    const [, notches] = rowsOf();
    const opened = rowsOf([notches.bucket]);
    expect(opened.map((r) => r.name)).toEqual(["Level C", ...NOTCHES.map((n) => `Level C${n}`)]);
    expect(opened.slice(1).every((r) => r.members.length === 1 && r.start === 0 && r.end === 4)).toBe(true);
  });

  it("splits a notch cut otherwise from the row of the rest, and says the runs on both sides", () => {
    const c = cuts();
    c[0].levels![4] = level(notchKey(4), "C4", { depth: 2, recorded: [0, 2] });
    const rows = rowsOf([], c);
    expect(rows.map((r) => r.which)).toEqual(["C", "C1 to C3, C5 to C14", "C4"]);
  });

  it("says a run of two or a gap by naming each: C2, C4 and C1, C2", () => {
    const { members } = membersOf(cuts(), { step: withTie(newStep("pocket", [13], [], setup), {}), design, thickness: 28, rest: false, wood: null });
    const by = (letters: string[]) => members.filter((m) => letters.includes(m.letter ?? ""));
    expect(whichWords(by(["C2", "C4"]), false)).toBe("C2, C4");
    expect(whichWords(by(["C1", "C2"]), false)).toBe("C1, C2");
    expect(whichWords(by(["C1", "C2", "C3"]), false)).toBe("C1 to C3");
  });
});

describe("a notch's letter, whatever the step picks", () => {
  const pocketStep = () => withTie(newStep("pocket", [13], [], setup), {});
  const levelsOf = (step: ReturnType<typeof pocketStep>): Levels | undefined => tieOf(step)?.levels;
  const click = (step: ReturnType<typeof pocketStep>, n: number) => {
    const chosen = chooseLevel(step, design, { shape: 13, key: notchKey(n) }, "toggle");
    if (!("step" in chosen)) throw new Error(chosen.refused);
    return chosen.step;
  };
  /** The core's cuts of the levels `keys` picked, in the order given, each with the letter the outline's list gives it. */
  const cutsOf = (keys: readonly string[]): ShapeCut[] => {
    const letterOf = (key: string) => (key === floorKey ? "C" : `C${NOTCHES.find((n) => notchKey(n) === key)}`);
    return [{ shape: 13, start: 0, depth: 4, through: false, levels: keys.map((key) => level(key, letterOf(key))) }];
  };

  it("keeps the others' letters, and what was typed for a notch, as notches are taken out by a click and put back", () => {
    let step = withEnd(pocketStep(), { shape: 13, key: notchKey(5) }, "depth", 2);
    step = click(step, 2);
    const all = AREAS.map((a) => a.key!);
    expect(levelsOf(step)).toEqual({ "13": all.filter((k) => k !== notchKey(2)) });
    step = click(click(step, 3), 2);
    // Put back last in the step's list, it is still C2: the rows go by the outline's list.
    const picked = levelsOf(step)!["13"];
    expect(picked[picked.length - 1]).toBe(notchKey(2));
    const rows = rowsOf([], cutsOf(picked.filter((k) => k !== "area@top")));
    expect(rows.map((r) => r.which)).toEqual(["C", "C1, C2, C4 to C14"]);
    expect(endTyped(step, { shape: 13, key: notchKey(5) }, "depth")).toBe(2);
    // All of them again: the part whole, and the notch still typed.
    step = click(step, 3);
    expect(levelsOf(step)).toBeUndefined();
    expect(endTyped(step, { shape: 13, key: notchKey(5) }, "depth")).toBe(2);
  });

  it("letters the rows the same whatever order the cuts come in, with a gap where a notch is not picked", () => {
    const keys = [floorKey, ...NOTCHES.filter((n) => n !== 2).map(notchKey)];
    const reversed = [...keys].reverse();
    for (const order of [keys, reversed]) {
      const { members } = membersOf(cutsOf(order), { step: withTie(newStep("pocket", [13], [], setup), {}), design, thickness: 28, rest: false, wood: null });
      expect(members.map((m) => [m.letter, m.order]).sort((a, b) => Number(a[1]) - Number(b[1]))).toEqual([["C", 1], ...NOTCHES.filter((n) => n !== 2).map((n) => [`C${n}`, n + 1])]);
      expect(rowsOf([], cutsOf(order)).map((r) => r.which)).toEqual(["C", "C1, C3 to C14"]);
    }
  });
});

describe("a level's name from its letter", () => {
  it("puts the outline's id before a letter with a number or a dash, as before one without", () => {
    expect(letterWords("C", 13, true)).toBe("13C");
    expect(letterWords("C1", 13, true)).toBe("13C1");
    expect(letterWords("Top-1", 13, true)).toBe("13 Top-1");
    expect(letterWords("Top 2", 13, true)).toBe("13 Top 2");
    expect(letterWords("C1", 13, false)).toBe("C1");
  });

  it("calls a piece of a top Level Top-1 and the top itself Top of the part", () => {
    const tops: FlatArea[] = [
      { key: "area@t/p@50,6", outer: rect(0, 0, 100, 20), floor: 28 },
      { key: "area@t/p@50,40", outer: rect(0, 30, 100, 50), floor: 28 },
      { key: "area@d", outer: rect(10, 4, 90, 16), top: 28, floor: 20 },
    ];
    const d: Design = { ...design, regions: [{ ...design.regions[0], feature: feature({ kind: "outline", floor: 0, areas: tops }) }] };
    const c: ShapeCut[] = [{ shape: 13, start: 0, depth: 8, through: false, levels: [level("area@t/p@50,6", "Top", { depth: 0, nothingToCut: "Nothing to cut: it is the stock's top." }), level("area@t/p@50,40", "Top-1", { depth: 0, nothingToCut: "Nothing to cut: it is the stock's top." }), level("area@d", "A", { depth: 8, recorded: [0, 8] })] }];
    const { members } = membersOf(c, { step: withTie(newStep("pocket", [13], [], setup), {}), design: d, thickness: 28, rest: false, wood: null });
    expect(members.map((m) => m.label)).toEqual(["A"]);
    const only = groupsOf(membersOf([{ ...c[0], levels: c[0].levels!.slice(0, 2) }], { step: withTie(newStep("pocket", [13], [], setup), {}), design: d, thickness: 28, rest: false, wood: null }).members);
    expect(only.map((r) => [r.name, r.which])).toEqual([["2 levels", "Top, Top-1"]]);
    const opened = groupsOf(membersOf([{ ...c[0], levels: c[0].levels!.slice(0, 2) }], { step: withTie(newStep("pocket", [13], [], setup), {}), design: d, thickness: 28, rest: false, wood: null }).members, new Set([only[0].bucket]));
    expect(opened.map((r) => r.name)).toEqual(["Top of the part", "Level Top-1"]);
  });

  it("does not take a sentence about Level C1 or Level Top-1 for one about Level C or Level Top", () => {
    const members = [
      { shape: 13, key: "a", letter: "C" },
      { shape: 13, key: "b", letter: "C1" },
      { shape: 13, key: "c", letter: "Top" },
      { shape: 13, key: "d", letter: "Top-1" },
    ];
    expect(levelsNamed("Level C1 is deeper than the tool reaches.", members)).toEqual(["13/b"]);
    expect(levelsNamed("Level C is deeper.", members)).toEqual(["13/a"]);
    expect(levelsNamed("Level Top-1 has nothing to cut.", members)).toEqual(["13/d"]);
    expect(levelsNamed("Level Top has nothing to cut.", members)).toEqual(["13/c"]);
  });
});
