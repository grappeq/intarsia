// What is typed for a shape's start and for the levels of an outline: set, held to the shapes and levels the step keeps, carried
// to a new file's keys, recorded as built, and taken as an agent gives it.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Project, Ring, ShapeCut, Step } from "../core/types";
import { duplicateStep, newProject, newStep } from "../state/model";
import { initial, reducer } from "../state/store";
import { builtLevelsFrom, stepsToAsk, withBuilt, withBuiltPruned } from "./built";
import {
  depthsHeld,
  endTyped,
  levelCutsOf,
  levelCutsProblem,
  withStaleLevelCutsDropped,
  startTyped,
  startsOf,
  startsProblem,
  withDepthsPruned,
  withEnd,
  withGroupEnd,
  withOwnDepthsDropped,
} from "./depths";
import { stepsWithLevelsCarried, withLevels, withShapeTakenOut } from "./levels";
import { tieOf, withTie } from "./tie";

const setup = newProject().setup;
const rect = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const design: Design = {
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  regions: [
    { id: 11, outer: rect(0, 0, 10, 10), holes: [], feature: { model: 1, key: "a", kind: "area", floor: 7, top: 12 } },
    { id: 13, outer: rect(0, 0, 100, 100), holes: [], feature: { model: 1, key: "o", kind: "outline", floor: 0, areas: [{ key: "k1", outer: rect(0, 0, 100, 100), floor: 12 }, { key: "k2", outer: rect(10, 10, 20, 20), top: 12, floor: 7 }] } },
  ],
  layers: [],
};
const pocket = (ids: number[], tie = {}): Step => withTie(newStep("pocket", ids, [], setup), tie);

describe("a start typed for a shape", () => {
  it("is set to the thousandth, changed and taken out, and the part's own start typed is none", () => {
    const set = withEnd(pocket([11]), { shape: 11 }, "start", 2.0004);
    expect(startsOf(set)).toEqual({ "11": 2 });
    expect(withEnd(set, { shape: 11 }, "start", 2)).toBe(set);
    expect(startsOf(withEnd(set, { shape: 11 }, "start", 3.5))).toEqual({ "11": 3.5 });
    expect(startsOf(withEnd(set, { shape: 11 }, "start", 6, 6))).toEqual({});
    const out = withEnd(set, { shape: 11 }, "start", undefined);
    expect(tieOf(out)).toEqual({});
    expect(withEnd(out, { shape: 11 }, "start", undefined)).toBe(out);
  });

  it("is read from its field: 0 up to under the stock's thickness, empty for none", () => {
    expect(startTyped("", 18)).toEqual({ depth: undefined });
    expect(startTyped("0", 18)).toEqual({ depth: 0 });
    expect(startTyped(" 3,5 ", 18)).toEqual({ depth: 3.5 });
    expect(startTyped("17.999", 18)).toEqual({ depth: 17.999 });
    for (const text of ["18", "18.0004"]) expect(startTyped(text, 18), text).toEqual({ refused: "From must be less than 18 mm." });
    expect(startTyped("-1", 18)).toEqual({ refused: "From can't be below 0." });
    for (const text of ["1e1", "abc", "Infinity"]) expect(startTyped(text, 18), text).toEqual({ refused: "Type a number in mm." });
  });

  it("goes with its shape wherever a shape leaves the step or the drawing", () => {
    const step = withEnd(withEnd(pocket([11, 12]), { shape: 11 }, "start", 2), { shape: 12 }, "start", 3);
    expect(startsOf(depthsHeld(step, (id) => id !== 12))).toEqual({ "11": 2 });
    expect(startsOf(withShapeTakenOut(step, design, 11))).toEqual({ "12": 3 });
    const project = { ...initial.project, design, steps: [step] } as Project;
    expect(startsOf(withDepthsPruned(project).steps[0])).toEqual({ "11": 2 });
  });

  it("is judged against the step's shapes by an agent's check", () => {
    const step = withEnd(pocket([11]), { shape: 11 }, "start", 3);
    expect(startsProblem(step, design, 18)).toBeNull();
    expect(startsProblem({ ...step, regionIds: [] }, design, 18)).toMatch(/^Shape 11 is not among the step's shapes/);
    expect(startsProblem(withEnd(withLevels(pocket([13]), {}), { shape: 13 }, "start", 3), design, 18)).toMatch(/type the start of each of its levels/);
    expect(startsProblem(withEnd(pocket([11]), { shape: 11 }, "start", 18), design, 18)).toMatch(/must be a number from 0 to under 18 mm/);
  });
});

describe("the start and the end typed for a level", () => {
  const level = { shape: 13, key: "k2" };

  it("are set one at a time into one entry, and the entry goes with its last end", () => {
    const a = withEnd(pocket([13]), level, "depth", 5);
    const b = withEnd(a, level, "start", 1);
    expect(levelCutsOf(b)).toEqual({ "13": { k2: { depth: 5, start: 1 } } });
    const c = withEnd(b, level, "depth", undefined);
    expect(levelCutsOf(c)).toEqual({ "13": { k2: { start: 1 } } });
    expect(tieOf(withEnd(c, level, "start", undefined))).toEqual({});
    expect(endTyped(b, level, "depth")).toBe(5);
    expect(endTyped(b, { shape: 13, key: "k1" }, "depth")).toBeUndefined();
  });

  it("are typed for every member of a group in one change", () => {
    const members = [{ shape: 13, key: "k1" }, { shape: 13, key: "k2" }];
    const step = withGroupEnd(pocket([13]), members, "depth", 9, [9, 10]);
    // The first is the part's own end: none typed for it.
    expect(levelCutsOf(step)).toEqual({ "13": { k2: { depth: 9 } } });
  });

  it("go with the level, or the outline, that the step no longer clears", () => {
    const step = withEnd(withEnd(withLevels(pocket([13]), { "13": ["k1", "k2"] }), { shape: 13, key: "k1" }, "depth", 8), level, "start", 2);
    const less = withLevels(step, { "13": ["k2"] });
    expect(levelCutsOf(depthsHeld(less))).toEqual({ "13": { k2: { start: 2 } } });
    expect(levelCutsOf(depthsHeld({ ...step, regionIds: [] }))).toEqual({});
    expect(tieOf(depthsHeld({ ...step, regionIds: [] }))).toEqual({ levels: { "13": ["k1", "k2"] } });
  });

  it("are judged against the outline's keys, and need a start or a depth", () => {
    const ok = withEnd(pocket([13]), level, "depth", 5);
    expect(levelCutsProblem(ok, design, 18)).toBeNull();
    expect(levelCutsProblem(withEnd(pocket([13]), { shape: 13, key: "gone" }, "depth", 5), design, 18)).toMatch(/^Shape 13 has no level "gone"/);
    expect(levelCutsProblem(withEnd(pocket([13]), level, "depth", 21), design, 18)).toMatch(/must be a number more than 0 and at most 20 mm/);
    expect(levelCutsProblem(withEnd(pocket([13]), level, "start", 18), design, 18)).toMatch(/under 18 mm/);
    expect(levelCutsProblem(withTie(pocket([13]), { levelCuts: { "13": { k2: {} } } }), design, 18)).toMatch(/neither a start nor a depth/);
    expect(levelCutsProblem(withEnd(pocket([11]), { shape: 11, key: "k" }, "depth", 5), design, 18)).toMatch(/^Shape 11 is not a part's outline/);
  });

  it("are none where they are the part's own, as the core says it", () => {
    const step = withEnd(withEnd(pocket([13]), level, "depth", 5), level, "start", 12);
    const cut: ShapeCut = { shape: 13, start: 0, depth: 5, through: false, levels: [{ key: "k2", letter: "A", start: 12, depth: 5, through: false, recorded: [12, 5], part: { start: 12, depth: 5, through: false } }] };
    expect(levelCutsOf(withOwnDepthsDropped(step, [cut]))).toEqual({});
    const differs: ShapeCut = { ...cut, levels: [{ ...cut.levels![0], part: { start: 11, depth: 7, through: false } }] };
    expect(withOwnDepthsDropped(step, [differs])).toBe(step);
  });
});

describe("the levels a step records and carries", () => {
  it("records each level cleared by outline and key, for the outlines the step holds, and leaves out one with nothing to cut", () => {
    const cuts: ShapeCut[] = [
      { shape: 13, start: 0, depth: 7, through: false, levels: [{ key: "k1", letter: "A", start: 0, depth: 5, through: false, recorded: [0, 5] }, { key: "k2", letter: "B", start: 5, depth: 5, through: false, recorded: null, nothingToCut: "x" }] },
      { shape: 99, start: 0, depth: 1, through: false, levels: [{ key: "z", letter: "A", start: 0, depth: 1, through: false, recorded: [0, 1] }] },
    ];
    expect(builtLevelsFrom({ regionIds: [13] }, cuts)).toEqual({ "13": { k1: [0, 5] } });
  });

  it("are written beside the shapes' record, kept to the outlines the drawing has, and asked of", () => {
    const step = pocket([13]);
    const project = { ...initial.project, design, steps: [step] } as Project;
    const written = withBuilt(project, { [step.id]: {} }, 18, { [step.id]: { "13": { k1: [0, 5] }, "77": { q: [0, 1] } } });
    expect(tieOf(written.steps[0])).toMatchObject({ builtLevels: { "13": { k1: [0, 5] } }, builtStock: 18 });
    expect(withBuilt(written, { [step.id]: {} }, 18, { [step.id]: { "13": { k1: [0, 5] } } })).toBe(written);
    expect(stepsToAsk(written)).toEqual([step.id]);
    // One written to the outlines that go from the drawing is pruned.
    const gone = withBuiltPruned({ ...written, design: { ...design, regions: design.regions.filter((r) => r.id !== 13) } });
    expect(tieOf(gone.steps[0])?.builtLevels).toBeUndefined();
  });

  it("is not copied with a step, as what the original cut is its own", () => {
    const step = pocket([13], { built: { "13": [0, 5] }, builtLevels: { "13": { k1: [0, 5] } }, levelCuts: { "13": { k1: { depth: 5 } } }, starts: { "11": 2 } });
    const copy = duplicateStep(step, [step])!;
    expect(tieOf(copy)).toEqual({ levelCuts: { "13": { k1: { depth: 5 } } }, starts: { "11": 2 } });
  });

  it("go along with the levels picked to a new file's keys, two that come to one being one", () => {
    const step = pocket([13], {
      levels: { "13": ["old1", "old2"] },
      levelCuts: { "13": { old1: { depth: 5 }, other: { start: 1 } } },
      builtLevels: { "13": { old1: [0, 5], old2: [5, 6] } },
      starts: { "11": 2 },
    });
    const [carried] = stepsWithLevelsCarried([step], new Map([[13, new Map([["old1", ["new1"]], ["old2", ["new1"]]])]]));
    expect(tieOf(carried)).toEqual({
      levels: { "13": ["new1"] },
      levelCuts: { "13": { new1: { depth: 5 }, other: { start: 1 } } },
      starts: { "11": 2 },
    });
    // Two old keys that come to one level, with numbers that differ, leave none: what is recorded of them says nothing true of it.
    expect(tieOf(carried)?.builtLevels).toBeUndefined();
    // Where both agree the number is kept.
    const agreeing = pocket([13], { levelCuts: { "13": { old1: { depth: 5 }, old2: { depth: 5 } } } });
    expect(tieOf(stepsWithLevelsCarried([agreeing], new Map([[13, new Map([["old1", ["new1"]], ["old2", ["new1"]]])]]))[0])?.levelCuts).toEqual({ "13": { new1: { depth: 5 } } });
    const differing = pocket([13], { levelCuts: { "13": { old1: { depth: 5 }, old2: { depth: 6 } } } });
    expect(tieOf(stepsWithLevelsCarried([differing], new Map([[13, new Map([["old1", ["new1"]], ["old2", ["new1"]]])]]))[0])?.levelCuts).toBeUndefined();
    // A step with none of it, or an outline not carried, is as it was.
    const plain = pocket([11]);
    expect(stepsWithLevelsCarried([plain], new Map([[13, new Map([["a", ["b"]]])]]))[0]).toBe(plain);
    const only = pocket([13], { levelCuts: { "13": { old1: { depth: 5 } } } });
    expect(tieOf(stepsWithLevelsCarried([only], new Map([[13, new Map([["old1", ["new1"]]])]]))[0])?.levelCuts).toEqual({ "13": { new1: { depth: 5 } } });
  });
});

describe("the group picked in the page's state", () => {
  it("is kept with its step, and cleared by none, with no change where it is the same", () => {
    const members = [{ shape: 11 }, { shape: 13, key: "k1" }];
    const picked = reducer(initial, { type: "pickGroup", stepId: "s", members });
    expect(picked.pickedGroup).toEqual({ stepId: "s", members });
    expect(reducer(picked, { type: "pickGroup", stepId: "s", members: [...members] })).toBe(picked);
    expect(reducer(picked, { type: "pickGroup", stepId: "s", members: [{ shape: 11 }] }).pickedGroup?.members).toEqual([{ shape: 11 }]);
    expect(reducer(picked, { type: "pickGroup", stepId: "s", members: null }).pickedGroup).toBeNull();
    expect(reducer(picked, { type: "pickGroup", stepId: "s", members: [] }).pickedGroup).toBeNull();
    expect(reducer(initial, { type: "pickGroup", stepId: "s", members: null })).toBe(initial);
  });
});

describe("what a part's new file leaves typed for levels it no longer has", () => {
  const withKeys = (keys: string[]): Design => ({ ...design, regions: design.regions.map((r) => (r.id === 13 ? { ...r, feature: { ...r.feature!, kind: "outline" as const, areas: keys.map((key, i) => ({ key, outer: rect(0, 0, 10 - i, 10), floor: 5 - i })) } } : r)) });
  it("is dropped, and what the outline still has is kept", () => {
    const step = pocket([13], { levelCuts: { "13": { gone: { depth: 5 }, k1: { depth: 4 } } } });
    const next = withStaleLevelCutsDropped(step, withKeys(["k1", "k2"]));
    expect(tieOf(next)?.levelCuts).toEqual({ "13": { k1: { depth: 4 } } });
    // A key an agent names is left for the check to refuse.
    expect(tieOf(withStaleLevelCutsDropped(step, withKeys(["k1"]), { "13": ["gone"] }))?.levelCuts).toEqual({ "13": { gone: { depth: 5 }, k1: { depth: 4 } } });
    expect(withStaleLevelCutsDropped(pocket([13], { levelCuts: { "13": { k1: { depth: 4 } } } }), withKeys(["k1"]))).toMatchObject({});
  });
});
