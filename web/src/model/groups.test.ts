import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Feature, FlatArea, LevelCut, Ring, ShapeCut, Step, StepWood } from "../core/types";
import { newProject, newStep } from "../state/model";
import { endTyped, withEnd } from "./depths";
import {
  groupFieldTaken,
  groupName,
  groupsOf,
  groupWarnings,
  isPicked,
  membersOf,
  membersOfGroup,
  partsWords,
  sizeOf,
  whichWords,
  firstToCut,
  pickedRow,
  withGroupEndOwn,
  withGroupGivenBack,
  withGroupTakenOut,
  type Group,
} from "./groups";
import { levelCutsOf, withOwnDepthsDropped } from "./depths";
import { withLevels } from "./levels";
import { withTie } from "./tie";

const setup = newProject().setup;
const rect = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const circle = (cx: number, cy: number, r: number): Ring => Array.from({ length: 64 }, (_, i) => [cx + r * Math.cos((i / 64) * 2 * Math.PI), cy + r * Math.sin((i / 64) * 2 * Math.PI)] as [number, number]);
const feature = (extra: Partial<Feature> = {}): Feature => ({ model: 1, key: "k", kind: "area", floor: 7, ...extra });

/** A coin box 28 mm thick: five alike slots (1 to 5), two round holes (6, 7), and the outline (13) with the keys A to C. */
const KEYS = ["area@a", "area@b", "area@c"];
const AREAS: FlatArea[] = [
  { key: KEYS[0], outer: rect(0, 0, 100, 100), floor: 16.5, open: true },
  { key: KEYS[1], outer: rect(10, 10, 50, 50), top: 16.5, floor: 13.5 },
  { key: KEYS[2], outer: rect(60, 10, 100, 50), top: 16.5, floor: 13.5 },
];
const slots = [1, 2, 3, 4, 5].map((id) => ({ id, outer: rect(0, id * 10, 39.5, id * 10 + 6.5), holes: [], feature: feature({ top: 28, floor: 5.25 }) }));
const holes = [6, 7].map((id) => ({ id, outer: circle(5, id * 10, 3.8), holes: [], feature: feature({ kind: "hole", top: 25, floor: 13, hole: { diameter: 7.6, end: "flat" as const } }) }));
const design = (extra: Design["regions"] = []): Design => ({
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  regions: [...slots, ...holes, { id: 13, outer: rect(0, 0, 100, 100), holes: [], feature: feature({ kind: "outline", floor: 0, areas: AREAS }) }, ...extra],
  layers: [],
});

const stepOf = (ids: number[], tie = {}, type: "pocket" | "contour" | "drill" = "pocket"): Step => withTie(newStep(type, ids, [], setup), tie);
const making = (step: Step, wood: StepWood | null = null, rest = false) => ({ step, design: design(), thickness: 28, rest, wood });
/** A slot as the core cuts it. */
const slot = (shape: number, extra: Partial<ShapeCut> = {}): ShapeCut => ({ shape, start: 0, depth: 22.75, through: false, end: 22.75, ...extra });
/** The letters the core gives the test's keys: "Top" for the part's own top, then A, B, C... */
const LETTERS: Record<string, string> = { "area@a": "A", "area@b": "B", "area@c": "C", t: "Top", p1: "A", p2: "B", p3: "C", q: "D", x: "A", y: "B" };
const level = (key: string, start: number, depth: number, extra: Partial<LevelCut> = {}): LevelCut => ({ key, letter: LETTERS[key] ?? key, start, depth, through: false, recorded: [start, depth], ...extra });
const outline = (levels: LevelCut[]): ShapeCut => ({ shape: 13, start: levels[0]?.start ?? 0, depth: levels[levels.length - 1]?.depth ?? 0, through: false, levels });
const groupsOfCuts = (cuts: ShapeCut[], step: Step, open: string[] = [], wood: StepWood | null = null) => groupsOf(membersOf(cuts, making(step, wood)).members, new Set(open));

describe("the rows of the depth table", () => {
  it("put five alike slots in one row named by kind, size and which", () => {
    const [row, ...rest] = groupsOfCuts([1, 2, 3, 4, 5].map((id) => slot(id)), stepOf([1, 2, 3, 4, 5]));
    expect(rest).toEqual([]);
    expect(row).toMatchObject({ name: "5 areas", size: "39.5 × 6.5 mm", which: "1 to 5", head: true, start: 0, end: 22.75 });
  });

  it("tell a round hole by its diameter, and list two shapes with a comma, not as a run", () => {
    const [row] = groupsOfCuts([6, 7].map((id) => slot(id)), stepOf([6, 7]));
    expect(row).toMatchObject({ name: "2 holes", size: "Ø 7.6 mm", which: "6, 7" });
  });

  it("give a slot cut otherwise a row of its own, and keep the order of the shapes", () => {
    const rows = groupsOfCuts([1, 2, 3, 4, 5].map((id) => slot(id, id === 3 ? { depth: 15, end: 15 } : {})), stepOf([1, 2, 3, 4, 5]));
    expect(rows.map((r) => [r.name, r.which])).toEqual([["4 areas", "1, 2, 4, 5"], ["Area 3", "3"]]);
  });

  it("do not join slots whose parts differ, though they are cut alike now", () => {
    // Slot 2 has its end typed to what slot 1 has by the part: cut alike, but the part's depths differ.
    const typed = withEnd(stepOf([1, 2]), { shape: 2 }, "depth", 22.75);
    const cuts = [slot(1), slot(2, { part: { start: 0, depth: 25, through: false }, partEnd: 25 })];
    expect(groupsOfCuts(cuts, typed).map((r) => r.which)).toEqual(["1", "2"]);
  });

  it("are a row to each shape where the kind is opened, with the triangle on the first of the kind only", () => {
    const rows = groupsOfCuts([1, 2, 3].map((id) => slot(id)), stepOf([1, 2, 3]), ["1"]);
    expect(rows.map((r) => [r.name, r.which, r.head])).toEqual([["Area 1", "1", true], ["Area 2", "2", false], ["Area 3", "3", false]]);
  });

  it("have no triangle where the kind has one shape only", () => {
    expect(groupsOfCuts([slot(1)], stepOf([1]))[0].head).toBe(false);
  });

  it("join sizes to 0.01 mm and tell those further apart", () => {
    const near = { ...slots[1], outer: rect(0, 20, 39.505, 26.5) };
    const far = { ...slots[2], outer: rect(0, 30, 39.6, 36.5) };
    const d: Design = { ...design(), regions: [slots[0], near, far] };
    const rows = groupsOf(membersOf([1, 2, 3].map((id) => slot(id)), { ...making(stepOf([1, 2, 3])), design: d }).members);
    expect(rows.map((r) => r.which)).toEqual(["1, 2", "3"]);
  });

  it("show a start and an end typed as typed, with the part's own for giving back", () => {
    const step = withEnd(withEnd(stepOf([1, 2]), { shape: 1 }, "depth", 20), { shape: 2 }, "depth", 20);
    const own = { part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 };
    const [row] = groupsOfCuts([slot(1, { depth: 20, end: 20, ...own }), slot(2, { depth: 20, end: 20, ...own })], step);
    expect(row).toMatchObject({ name: "2 areas", end: 20, endTyped: true, startTyped: false, ownEnd: 22.75, ownStart: 0 });
    expect(partsWords(row)).toBe("Part's: 0 to 22.75");
  });

  it("say what the part has as through, and none where the part has nothing to cut", () => {
    expect(partsWords({ ownStart: 3, ownEnd: 30.2, ownThrough: true })).toBe("Part's: 3 to through");
    expect(partsWords({ ownStart: 3, ownEnd: null, ownThrough: false })).toBe("Part's: none");
  });

  it("start where the wood stands, with only what is left cleared and no start typed, where that is deeper", () => {
    const wood: StepWood = { shapes: { "1": { over: 3, reachFrom: 3 } }, levels: {}, after: ["Facing 1"] };
    const withRest = groupsOf(membersOf([slot(1)], making(stepOf([1]), wood, true)).members);
    expect(withRest[0]).toMatchObject({ start: 3, ownStart: 0, startTyped: false });
    // Without it, or with the wood not known, the part's own start shows.
    expect(groupsOf(membersOf([slot(1)], making(stepOf([1]), wood, false)).members)[0].start).toBe(0);
    expect(groupsOf(membersOf([slot(1)], making(stepOf([1]), null, true)).members)[0].start).toBe(0);
  });
});

describe("the letters of the levels of an outline", () => {
  it("are the core's, as it says them: Top for the part's own top, then A, B, C...", () => {
    const rows = groupsOfCuts([outline([level("t", 0, 3, { letter: "Top" }), level("p1", 3, 8, { letter: "A" })])], stepOf([13]));
    expect(rows.map((r) => [r.name, r.which])).toEqual([["Top of the part", "Top"], ["Level A", "A"]]);
  });

  it("stay the same where only some levels are cleared", () => {
    const only = groupsOfCuts([outline([level(KEYS[1], 16.5, 13.5 + 1)])], stepOf([13]));
    expect(only.map((r) => [r.name, r.which])).toEqual([["Level B", "B"]]);
  });

  it("have the outline's id before the letter where the step has more than one outline", () => {
    const second = { id: 14, outer: rect(0, 0, 10, 10), holes: [], feature: feature({ kind: "outline", floor: 0, areas: [{ key: "x", outer: rect(0, 0, 10, 10), floor: 9 }, { key: "y", outer: rect(2, 2, 8, 8), floor: 5 }] }) };
    const cuts = [outline([level(KEYS[0], 0, 11.5)]), { ...outline([level("x", 0, 19), level("y", 19, 23)]), shape: 14 }];
    const d = design([second]);
    const rows = groupsOf(membersOf(cuts, { ...making(stepOf([13, 14])), design: d }).members);
    expect(rows.flatMap((r) => r.which)).toEqual(["13A", "14A", "14B"]);
  });

  it("make a run of more than two levels one phrase", () => {
    const members = membersOf([outline([level(KEYS[0], 0, 11.5), level(KEYS[1], 11.5, 14.5), level(KEYS[2], 11.5, 14.5)])], making(stepOf([13]))).members;
    expect(whichWords(members, false)).toBe("A to C");
    expect(whichWords(members.slice(1), false)).toBe("B, C");
  });
});

describe("one pocket inside another", () => {
  const outer = KEYS[0];
  const inner = KEYS[1];
  const innerToo = KEYS[2];

  it("case 1: with both cleared in one step the rows are the outer first, the inner from the outer's floor", () => {
    const rows = groupsOfCuts([outline([level(outer, 0, 11.5), level(inner, 11.5, 14.5)])], stepOf([13]));
    expect(rows.map((r) => [r.which, r.start, r.end])).toEqual([["A", 0, 11.5], ["B", 11.5, 14.5]]);
    // The outline has no row of its own.
    expect(rows.every((r) => r.members.every((m) => m.key !== undefined))).toBe(true);
  });

  it("case 2: only the inner, or only the outer, cleared has its one row", () => {
    const onlyInner = stepOf([13], { levels: { "13": [inner] } });
    const rows = groupsOfCuts([outline([level(inner, 16.5, 14.5)])], onlyInner);
    expect(rows.map((r) => [r.name, r.which, r.start])).toEqual([["Level B", "B", 16.5]]);
    const onlyOuter = groupsOfCuts([outline([level(outer, 0, 11.5)])], stepOf([13], { levels: { "13": [outer] } }));
    expect(onlyOuter.map((r) => r.which)).toEqual(["A"]);
  });

  it("case 3: an outer typed shallower than the part has the inner start on what is left standing", () => {
    const step = withEnd(stepOf([13]), { shape: 13, key: outer }, "depth", 9);
    const cuts = [outline([level(outer, 0, 9, { part: { start: 0, depth: 11.5, through: false } }), level(inner, 9, 14.5)])];
    const [a, b] = groupsOfCuts(cuts, step);
    expect(a).toMatchObject({ which: "A", end: 9, endTyped: true, ownEnd: 11.5 });
    expect(b).toMatchObject({ which: "B", start: 9, startTyped: false, endTyped: false });
    expect(partsWords(a)).toBe("Part's: 0 to 11.5");
  });

  it("case 5: an inner ending above the outer's floor has nothing to cut, said in the row", () => {
    const step = withEnd(stepOf([13]), { shape: 13, key: inner }, "depth", 10);
    const said = "Level B has nothing to cut: the level round it is cleared as deep as it is.";
    const cuts = [outline([level(outer, 0, 11.5), { ...level(inner, 11.5, 10, { part: { start: 11.5, depth: 14.5, through: false } }), nothingToCut: said, recorded: null }])];
    const [, b] = groupsOfCuts(cuts, step);
    expect(b).toMatchObject({ which: "B", nothing: said, endTyped: true, ownEnd: 14.5 });
  });

  it("case 11: a round hole with an id of its own inside a level is its own row, beside those of the levels", () => {
    const rows = groupsOfCuts([outline([level(outer, 0, 11.5), level(inner, 11.5, 14.5)]), slot(6, { start: 11.5, depth: 20, end: 20 })], stepOf([13, 6]));
    expect(rows.map((r) => [r.kind, r.name, r.which])).toEqual([["level", "Level A", "A"], ["level", "Level B", "B"], ["hole", "Hole 6", "6"]]);
    expect(rows[2].size).toBe("Ø 7.6 mm");
  });

  it("case 12: alike inner pockets in outers of different depths are not alike cut, and have rows apart", () => {
    const together = groupsOfCuts([outline([level(outer, 0, 11.5), level(inner, 11.5, 14.5), level(innerToo, 11.5, 14.5)])], stepOf([13]));
    expect(together.map((r) => r.which)).toEqual(["A", "B, C"]);
    // The second inner lies in an outer that ends higher: it starts there, and is a row of its own.
    const apart = groupsOfCuts([outline([level(outer, 0, 11.5), level(inner, 11.5, 14.5), level(innerToo, 9, 14.5)])], stepOf([13]));
    expect(apart.map((r) => r.which)).toEqual(["A", "B", "C"]);
  });
});

describe("what typing in a From or To field does to a group", () => {
  const five = (step: Step) => groupsOfCuts([1, 2, 3, 4, 5].map((id) => slot(id)), step)[0];

  it("types the number for every member in one change, to the thousandth", () => {
    const step = stepOf([1, 2, 3, 4, 5]);
    const taken = groupFieldTaken(step, five(step), "depth", "20.1234", "22.75", 28, false);
    expect(taken.refused).toBeNull();
    expect(taken.text).toBe("20.123");
    const next = taken.step!;
    expect([1, 2, 3, 4, 5].map((id) => endTyped(next, { shape: id }, "depth"))).toEqual([20.123, 20.123, 20.123, 20.123, 20.123]);
  });

  it("types a start as a From, to a level too, and none of the levels' other end", () => {
    const step = stepOf([13]);
    const [a] = groupsOfCuts([outline([level(KEYS[1], 16.5, 14.5)])], step);
    const taken = groupFieldTaken(step, a, "start", "2", "16.5", 28, false);
    expect(levelCutsOf(taken.step!)).toEqual({ "13": { [KEYS[1]]: { start: 2 } } });
  });

  it("takes the part's number typed again as none typed, and an emptied field too", () => {
    const step = stepOf([1, 2, 3, 4, 5]);
    const typed = groupFieldTaken(step, five(step), "depth", "20", "22.75", 28, false).step!;
    const row = groupsOfCuts([1, 2, 3, 4, 5].map((id) => slot(id, { depth: 20, end: 20, part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })), typed)[0];
    const again = groupFieldTaken(typed, row, "depth", "22.75", "20", 28, false);
    expect(again.step).toBeDefined();
    expect(Object.keys((again.step!.task as { fromModel?: Record<string, unknown> }).fromModel ?? {})).not.toContain("depths");
    const emptied = groupFieldTaken(typed, row, "depth", "  ", "20", 28, false);
    expect(emptied.text).toBe("22.75");
    expect(emptied.step).toBeDefined();
  });

  it("does nothing where the number is the one shown, and refuses what is no number or is out of range", () => {
    const step = stepOf([1, 2, 3, 4, 5]);
    const g = five(step);
    expect(groupFieldTaken(step, g, "depth", "22.75", "22.75", 28, false)).toEqual({ text: "22.75", refused: null });
    expect(groupFieldTaken(step, g, "depth", "abc", "22.75", 28, true)).toMatchObject({ text: "22.75", refused: "Type a number in mm." });
    expect(groupFieldTaken(step, g, "depth", "30.001", "22.75", 28, false).refused).toBe("To can be at most 30 mm.");
    expect(groupFieldTaken(step, g, "start", "28", "0", 28, false).refused).toBe("From must be less than 28 mm.");
    expect(groupFieldTaken(step, g, "start", "0", "3", 28, false).refused).toBeNull();
    // A refused field is left as it is typed, to be mended, until the field is left.
    expect(groupFieldTaken(step, g, "depth", "abc", "22.75", 28, false).text).toBe("abc");
  });

  it("is one change that gives the part's numbers back to every member, and takes the group out with what was typed for it", () => {
    let step = stepOf([1, 2, 3]);
    for (const id of [1, 2, 3]) step = withEnd(withEnd(step, { shape: id }, "depth", 20), { shape: id }, "start", 2);
    const row = groupsOfCuts([1, 2, 3].map((id) => slot(id, { start: 2, depth: 20, end: 20, part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })), step)[0];
    expect(row.startTyped && row.endTyped).toBe(true);
    const back = withGroupGivenBack(step, row);
    expect([1, 2, 3].every((id) => endTyped(back, { shape: id }, "depth") === undefined && endTyped(back, { shape: id }, "start") === undefined)).toBe(true);
    const out = withGroupTakenOut(step, design(), membersOfGroup(row));
    expect(out.regionIds).toEqual([]);
    expect((out.task as { fromModel?: Record<string, unknown> }).fromModel).toEqual({});
  });

  it("takes levels out one by one, with what was typed for them, and the outline with its last", () => {
    let step = withLevels(stepOf([13]), { "13": [KEYS[0], KEYS[1]] });
    step = withEnd(withEnd(step, { shape: 13, key: KEYS[1] }, "start", 12), { shape: 13, key: KEYS[0] }, "depth", 9);
    const out = withGroupTakenOut(step, design(), [{ shape: 13, key: KEYS[1] }]);
    expect(levelCutsOf(out)).toEqual({ "13": { [KEYS[0]]: { depth: 9 } } });
    const none = withGroupTakenOut(out, design(), [{ shape: 13, key: KEYS[0] }]);
    expect(none.regionIds).toEqual([]);
    expect(levelCutsOf(none)).toEqual({});
  });
});

describe("the warnings of a group", () => {
  const wood: StepWood = { shapes: { "1": { over: 3, reachFrom: 3 }, "2": { over: 3, reachFrom: 3 } }, levels: {}, after: [] };

  it("say wood stands over a typed start, with the number that mends it, and nothing without the wood", () => {
    const step = withEnd(withEnd(stepOf([1, 2]), { shape: 1 }, "start", 5), { shape: 2 }, "start", 5);
    const [row] = groupsOfCuts([slot(1, { start: 5, part: { start: 0, depth: 22.75, through: false } }), slot(2, { start: 5, part: { start: 0, depth: 22.75, through: false } })], step);
    expect(groupWarnings(row, wood, 12)[0]).toEqual({ text: "Material still stands here from 3 mm", fix: { label: "Start at 3", end: "start", value: 3 } });
    expect(groupWarnings(row, null, 12)).toEqual([]);
  });

  it("say a depth is too deep for the bit, where it reaches, and are silent for a bit with no length", () => {
    const [row] = groupsOfCuts([slot(1), slot(2)], stepOf([1, 2]));
    expect(groupWarnings(row, wood, 12)).toEqual([{ text: "Too deep for this bit: it reaches 15 mm here", fix: { label: "Stop at 15", end: "depth", value: 15 } }]);
    expect(groupWarnings(row, wood, null)).toEqual([]);
  });

  it("say how far a depth typed goes into the part", () => {
    const step = withEnd(stepOf([1]), { shape: 1 }, "depth", 23.5);
    const [row] = groupsOfCuts([slot(1, { depth: 23.5, end: 23.5, part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })], step);
    expect(groupWarnings(row, null, null)).toEqual([{ text: "0.75 mm into the part" }]);
  });

  it("take a level's wood from `over`, never from the wall beside it: over 10, reach from 0, start typed 10 is no warning", () => {
    const levelWood: StepWood = { shapes: {}, levels: { "13": { [KEYS[1]]: { over: 10, reachFrom: 0 } } }, after: [] };
    const step = withEnd(stepOf([13]), { shape: 13, key: KEYS[1] }, "start", 10);
    const [row] = groupsOfCuts([outline([level(KEYS[1], 10, 14.5, { part: { start: 11.5, depth: 14.5, through: false } })])], step);
    expect(groupWarnings(row, levelWood, null)).toEqual([]);
    const high = { ...levelWood, levels: { "13": { [KEYS[1]]: { over: 3, reachFrom: 0 } } } };
    expect(groupWarnings(row, high, null)[0].text).toBe("Material still stands here from 3 mm");
  });
});

describe("what a row is picked by", () => {
  it("holds its members, which the picked group of the page keeps", () => {
    const [row] = groupsOfCuts([outline([level(KEYS[0], 0, 11.5)])], stepOf([13]));
    expect(membersOfGroup(row)).toEqual([{ shape: 13, key: KEYS[0] }]);
    expect(isPicked(row, [{ shape: 13, key: KEYS[0] }])).toBe(true);
    expect(isPicked(row, [{ shape: 13 }, { shape: 13, key: KEYS[1] }])).toBe(false);
  });

  it("is named by its count", () => {
    expect([groupName("area", 1), groupName("area", 5), groupName("hole", 2), groupName("level", 3), groupName("edge", 2)]).toEqual(["1 area", "5 areas", "2 holes", "3 levels", "2 edges"]);
  });
});

describe("the size of a shape", () => {
  it("is the longer side first, whichever way it is turned, and a ring is told by its diameter", () => {
    expect(sizeOf(rect(0, 0, 6.5, 39.5), undefined, 1).words).toBe("39.5 × 6.5 mm");
    const turned: Ring = [[0, 0], [6.5 * Math.cos(1), 6.5 * Math.sin(1)], [6.5 * Math.cos(1) - 39.5 * Math.sin(1), 6.5 * Math.sin(1) + 39.5 * Math.cos(1)], [-39.5 * Math.sin(1), 39.5 * Math.cos(1)]];
    expect(sizeOf(turned, undefined, 1).words).toBe("39.5 × 6.5 mm");
    expect(sizeOf(circle(0, 0, 3.8), undefined, 1).words).toBe("Ø 7.6 mm");
    expect(sizeOf(rect(0, 0, 10, 10), undefined, 2).words).toBe("20 × 20 mm");
  });
});

// Keeps the helper in use for the type only.
export type { Group };

// The part's own top, and what the triangle opens.
describe("the rows of an outline whose top is the stock's own", () => {
  const nest = (areas: FlatArea[]): Design => ({ ...design(), regions: [{ id: 13, outer: rect(0, 0, 100, 100), holes: [], feature: feature({ kind: "outline", floor: 0, areas }) }] });
  // The top T (floor 28, the stock's top) is "Top"; the alike pockets A, B and C; D is another size.
  const AT: FlatArea[] = [
    { key: "t", outer: rect(0, 0, 100, 100), floor: 28 },
    { key: "p1", outer: rect(10, 10, 30, 30), floor: 20 },
    { key: "p2", outer: rect(40, 10, 60, 30), floor: 20 },
    { key: "p3", outer: rect(70, 10, 90, 30), floor: 20 },
    { key: "q", outer: rect(10, 50, 50, 90), floor: 14 },
  ];
  const own = { part: { start: 0, depth: 8, through: false } };
  const cuts = (): ShapeCut[] => [
    outline([
      level("t", 0, 0, { nothingToCut: "Nothing to cut: it is the stock's top.", part: { start: 0, depth: 0, through: false, nothing: true } }),
      level("p1", 0, 8, own),
      level("p2", 0, 8, own),
      level("p3", 1, 8, own),
      level("q", 8, 14, { part: { start: 8, depth: 14, through: false } }),
    ]),
  ];
  const rowsOf = (open: string[] = [], d = nest(AT), c = cuts()) => groupsOf(membersOf(c, { step: stepOf([13]), design: d, thickness: 28, rest: false, wood: null }).members, new Set(open));

  it("has no row for a level that is the stock's top with nothing typed, and the others keep their letters", () => {
    const { members } = membersOf(cuts(), { step: stepOf([13]), design: nest(AT), thickness: 28, rest: false, wood: null });
    expect(members.map((m) => m.label)).toEqual(["A", "B", "C", "D"]);
    expect(rowsOf().map((r) => r.which)).toEqual(["A, B", "C", "D"]);
  });

  it("keeps it where the step has nothing else to show", () => {
    const only = rowsOf([], nest(AT), [outline([cuts()[0].levels![0]])]);
    expect(only.map((r) => [r.name, r.nothing !== undefined])).toEqual([["Top of the part", true]]);
  });

  it("keeps it where something is typed for it", () => {
    const typed = withEnd(stepOf([13]), { shape: 13, key: "t" }, "depth", 3);
    const { members } = membersOf(cuts(), { step: typed, design: nest(AT), thickness: 28, rest: false, wood: null });
    expect(members.map((m) => m.label)).toContain("A");
  });

  it("puts the triangle on the first row of each bucket of more than one, and opens only that bucket", () => {
    const rows = rowsOf();
    // A, B and C are alike by nature, C cut from 1 mm: two rows, one bucket. E is alone.
    expect(rows.map((r) => [r.name, r.head])).toEqual([["2 levels", true], ["Level C", false], ["Level D", false]]);
    expect(rows[0].bucket).toBe(rows[1].bucket);
    expect(rows[2].bucket).not.toBe(rows[0].bucket);
    const opened = rowsOf([rows[0].bucket]);
    expect(opened.map((r) => [r.name, r.head])).toEqual([["Level A", true], ["Level B", false], ["Level C", false], ["Level D", false]]);
  });

  it("has the rows in the order of their letters, a group by its first, not in the order of the core", () => {
    const [outer] = cuts();
    const reversed = [{ ...outer, levels: [...outer.levels!].reverse() }];
    expect(rowsOf([], nest(AT), reversed).map((r) => r.which)).toEqual(["A, B", "C", "D"]);
  });

  it("is cut through, with nothing picked, at the first row that has something to cut", () => {
    const rows = rowsOf([], nest(AT), [outline([cuts()[0].levels![0], ...cuts()[0].levels!.slice(1)])]);
    expect(firstToCut(rows)?.which).toBe("A, B");
    const nothing = groupsOf(membersOf([outline([level("p1", 0, 0, { nothingToCut: "x" }), level("p2", 0, 8, own)])], { step: stepOf([13]), design: nest(AT), thickness: 28, rest: false, wood: null }).members);
    expect(nothing[0].nothing).toBeDefined();
    expect(firstToCut(nothing)?.which).toBe("B");
  });
});

describe("a number typed while the core's answer is not of the step as it stands", () => {
  const step = stepOf([1]);
  const [row] = groupsOfCuts([slot(1)], step);
  it("is dropped as the part's own where the answer is fresh, and kept where it is not", () => {
    expect(groupFieldTaken(step, row, "depth", "22.75", "20", 28, false).step).toBeUndefined();
    const stale = groupFieldTaken(step, row, "depth", "22.75", "20", 28, false, false);
    expect(stale.step).toBeDefined();
    expect(stale.value).toBe(22.75);
    expect(endTyped(stale.step!, { shape: 1 }, "depth")).toBe(22.75);
    expect(withGroupEndOwn(step, row, "depth", 22.75)).toBe(step);
    expect(endTyped(withGroupEndOwn(step, row, "depth", 22.75, false), { shape: 1 }, "depth")).toBe(22.75);
  });
  it("is dropped, once a fresh answer says it is the part's own", () => {
    const kept = withGroupEndOwn(step, row, "depth", 22.75, false);
    expect(withOwnDepthsDropped(kept, [slot(1, { part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })])).not.toBe(kept);
    expect(endTyped(withOwnDepthsDropped(kept, [slot(1, { part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })]), { shape: 1 }, "depth")).toBeUndefined();
  });
});

describe("a field taken: Enter, then leaving it", () => {
  const step = stepOf([1]);
  const [row] = groupsOfCuts([slot(1)], step);
  it("types a number once: the second finds the step as it is typed, and does nothing", () => {
    const first = groupFieldTaken(step, row, "depth", "20", "22.75", 28, false);
    expect(first).toMatchObject({ text: "20", refused: null, value: 20 });
    const [typed] = groupsOfCuts([slot(1, { depth: 20, end: 20, part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })], first.step!);
    expect(groupFieldTaken(first.step!, typed, "depth", "20", "20", 28, true)).toEqual({ text: "20", refused: null });
  });
  it("says a refusal in the words, keeps the text on Enter, and puts back what was shown on leaving", () => {
    expect(groupFieldTaken(step, row, "depth", "99", "22.75", 28, false)).toMatchObject({ text: "99", refused: "To can be at most 30 mm." });
    expect(groupFieldTaken(step, row, "depth", "99", "22.75", 28, true)).toMatchObject({ text: "22.75", refused: "To can be at most 30 mm." });
    expect(groupFieldTaken(step, row, "start", "-2", "0", 28, true).refused).toBe("From can't be below 0.");
    expect(groupFieldTaken(step, row, "depth", "x", "22.75", 28, false).refused).toBe("Type a number in mm.");
  });
  it("gives the part's own back where it is emptied, and takes the part's own typed as none typed", () => {
    const typed = groupFieldTaken(step, row, "depth", "20", "22.75", 28, false).step!;
    const [two] = groupsOfCuts([slot(1, { depth: 20, end: 20, part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })], typed);
    expect(groupFieldTaken(typed, two, "depth", "", "20", 28, true).step).toBeDefined();
    expect(endTyped(groupFieldTaken(typed, two, "depth", "22.75", "20", 28, true).step!, { shape: 1 }, "depth")).toBeUndefined();
  });
});

describe("only what is left, in rows", () => {
  const wood = (over: number): StepWood => ({ shapes: { "1": { over, reachFrom: over }, "2": { over, reachFrom: over }, "3": { over: over + 2, reachFrom: over + 2 } }, levels: {}, after: ["Facing 1"] });
  it("shows the wood's top as the From and the part's start as the part's", () => {
    const [row] = groupsOf(membersOf([slot(1)], making(stepOf([1]), wood(3), true)).members);
    expect(row).toMatchObject({ start: 3, ownStart: 0, startTyped: false });
    expect(partsWords(row)).toBe("Part's: 0 to 22.75");
  });
  it("takes the part's start typed as none typed, and the wood's top shown, or another, as a start typed", () => {
    const step = stepOf([1]);
    const [row] = groupsOf(membersOf([slot(1)], making(step, wood(3), true)).members);
    expect(groupFieldTaken(step, row, "start", "0", "3", 28, false).step).toBeUndefined();
    expect(groupFieldTaken(step, row, "start", "4", "3", 28, false)).toMatchObject({ value: 4 });
  });
  it("does not split alike shapes by the wood: they stay one bucket, with the triangle, though cut from where it stands", () => {
    const rows = groupsOf(membersOf([1, 2, 3].map((id) => slot(id)), making(stepOf([1, 2, 3]), wood(3), true)).members);
    expect(rows.map((r) => [r.which, r.start, r.head])).toEqual([["1, 2", 3, true], ["3", 5, false]]);
    expect(rows[0].bucket).toBe(rows[1].bucket);
  });
});

describe("a level's was, and one pocket inside another as the page shows it", () => {
  it("reads what a level was cut to when its step was last generated, in the one form", () => {
    const [row] = groupsOfCuts([outline([level(KEYS[1], 0, 8, { recorded: [0, 8], was: [0, 11] })])], stepOf([13]));
    const member = row.members[0];
    expect(member.was?.text).toBe("was 0 to 11");
  });
  const two = (outer: [number, number], inner: [number, number], extra: Partial<LevelCut> = {}) => groupsOfCuts([outline([level(KEYS[0], outer[0], outer[1]), level(KEYS[1], inner[0], inner[1], extra)])], stepOf([13]));
  it("case 6: an inner that starts above the outer's floor, in the air, or below it, in wood, has its start as the core says it", () => {
    expect(two([0, 8], [5, 14]).map((r) => [r.which, r.start])).toEqual([["A", 0], ["B", 5]]);
    expect(two([0, 8], [10, 14]).map((r) => [r.which, r.start])).toEqual([["A", 0], ["B", 10]]);
  });
  it("case 7: the two in two steps, either first, shows what the core says of this step's own level, from the surface where the other is not first", () => {
    const only = groupsOfCuts([outline([level(KEYS[1], 0, 14)])], stepOf([13]));
    expect(only.map((r) => [r.which, r.start, r.end])).toEqual([["B", 0, 14]]);
    const after = groupsOfCuts([outline([level(KEYS[1], 8, 14)])], stepOf([13]));
    expect(after.map((r) => [r.which, r.start, r.end])).toEqual([["B", 8, 14]]);
  });
  it("case 8: with only what is left, the inner starts where the wood stands over it, and the part's start stays the part's", () => {
    const wood: StepWood = { shapes: {}, levels: { "13": { [KEYS[1]]: { over: 8, reachFrom: 8 } } }, after: ["Pocket 1"] };
    const [row] = groupsOf(membersOf([outline([level(KEYS[1], 0, 14, { part: { start: 0, depth: 14, through: false } })])], making(stepOf([13]), wood, true)).members);
    expect(row).toMatchObject({ start: 8, ownStart: 0, startTyped: false });
  });
});

describe("the row shown where the picked one is gone", () => {
  it("is the first with something to cut, for the line and the picture alike", () => {
    const rows = groupsOfCuts([slot(1, { nothingToCut: "x" }), slot(2), slot(3, { depth: 15, end: 15 })], stepOf([1, 2, 3]));
    expect(pickedRow(rows, [{ shape: 3 }])?.which).toBe("3");
    // Undone, taken out by an agent, or a shape deleted: none of the rows holds it.
    expect(pickedRow(rows, [{ shape: 99 }])?.which).toBe("2");
    expect(pickedRow(rows, [])?.which).toBe("2");
  });
  it("has none where there are no rows", () => {
    expect(pickedRow([], [{ shape: 1 }])).toBeUndefined();
  });
});

describe("a row with nothing to cut", () => {
  it("has no warning of the wood or the bit", () => {
    const wood: StepWood = { shapes: { "1": { over: 3, reachFrom: 3 } }, levels: {}, after: [] };
    const step = withEnd(stepOf([1]), { shape: 1 }, "start", 5);
    const [row] = groupsOfCuts([slot(1, { start: 5, nothingToCut: "Nothing to cut." })], step);
    expect(groupWarnings(row, wood, 12)).toEqual([]);
    const [live] = groupsOfCuts([slot(1, { start: 5 })], step);
    expect(groupWarnings(live, wood, 12).length).toBeGreaterThan(0);
  });
});
