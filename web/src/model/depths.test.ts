import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Feature, ShapeCut, Step, StepType } from "../core/types";
import { newProject, newStep } from "../state/model";
import { initial, reducer } from "../state/store";
import { changedSinceBuilt, wasWords } from "./built";
import { cutRow, hotRowSelector, isHot, ownWords, rowEnd, scrollToSee } from "./cuts";
import {
  MOST_PAST,
  deepestTyped,
  depthTyped,
  depthsOf,
  depthsProblem,
  fieldShows,
  fieldTaken,
  isShapeKey,
  takesDepth,
  withDepth,
  withDepthsPruned,
  withOwnDepthsDropped,
} from "./depths";
import { throughShapes, vbitProblem, withTie } from "./tie";

const feature = (extra: Partial<Feature> = {}): Feature => ({ model: 1, key: "k", kind: "area", floor: 7, ...extra });
const setup = newProject().setup;
/** A step of this type tied to the model, on these shapes, with these depths typed. */
const tied = (type: StepType, regionIds: number[], depths?: Record<string, number>): Step =>
  withTie(newStep(type, regionIds, [], setup), depths ? { depths } : {});

/** A pocket (11), a way through (12), the outline (13), and a drawn square (0). */
const design: Design = {
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  regions: [
    { id: 0, outer: [], holes: [] },
    { id: 11, layer: 1, outer: [], holes: [], feature: feature({ top: 12 }) },
    { id: 12, layer: 1, outer: [], holes: [], feature: feature({ floor: 0, top: 7 }) },
    { id: 13, layer: 1, outer: [], holes: [], feature: feature({ kind: "outline", floor: 0 }) },
  ],
  layers: [{ id: 1, name: "bracket.step", locked: true, model: 1 }],
  models: [{ id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [0, 0], size: [80, 60, 12] }],
};

describe("a depth typed for a shape", () => {
  it("is set, changed and taken out by shape, and the part's own depth typed again is none", () => {
    const step = tied("pocket", [11, 12]);
    const typed = withDepth(step, 12, 9, 12.2);
    expect(depthsOf(typed)).toEqual({ "12": 9 });
    expect(depthsOf(withDepth(typed, 11, 4, 5.5))).toEqual({ "12": 9, "11": 4 });
    expect(depthsOf(withDepth(typed, 12, 10, 12.2))).toEqual({ "12": 10 });
    // Taken out: none left, and none written.
    const back = withDepth(typed, 12, undefined, 12.2);
    expect(back.task.type === "pocket" && back.task.fromModel).toEqual({});
    // The part's own, to the thousandth the file cuts it to; a depth is kept to the thousandth.
    expect(withDepth(typed, 12, 12.2, 12.2).task).toEqual(back.task);
    expect(withDepth(typed, 12, 12.2004, 12.2).task).toEqual(back.task);
    expect(depthsOf(withDepth(typed, 12, 12.204, 12.2))).toEqual({ "12": 12.204 });
    expect(depthsOf(withDepth(typed, 12, 12.2106, 12.2))).toEqual({ "12": 12.211 });
    // Nothing changes: the same step.
    expect(withDepth(typed, 12, 9, 12.2)).toBe(typed);
    expect(withDepth(step, 12, undefined, 12.2)).toBe(step);
    // A part with nothing to cut has no own depth: any depth typed is kept.
    expect(depthsOf(withDepth(step, 11, 3, null))).toEqual({ "11": 3 });
    // A step not tied has none.
    const drawn = newStep("pocket", [0], [], setup);
    expect(withDepth(drawn, 0, 3, 5)).toBe(drawn);
  });

  it("is read from its field: more than 0 and at most 2 mm past the stock's bottom, empty for none", () => {
    expect(MOST_PAST).toBe(2);
    expect(deepestTyped(12)).toBe(14);
    expect(depthTyped("9", 12)).toEqual({ depth: 9 });
    expect(depthTyped(" 12,5 ", 12)).toEqual({ depth: 12.5 });
    expect(depthTyped("14", 12)).toEqual({ depth: 14 });
    expect(depthTyped("", 12)).toEqual({ depth: undefined });
    expect(depthTyped("12.", 12)).toEqual({ depth: 12 });
    expect(depthTyped(".5", 12)).toEqual({ depth: 0.5 });
    // To the thousandth, as the core judges it: what rounds to the limit is at it, a hair past the thickness a thousandth past.
    expect(depthTyped("14.0004", 12)).toEqual({ depth: 14 });
    expect(depthTyped("12.0006", 12)).toEqual({ depth: 12.001 });
    expect(depthTyped("12.0004", 12)).toEqual({ depth: 12 });
    expect(depthTyped("0.0004", 12)).toEqual({ refused: "From more than 0 to 14 mm." });
    // Only digits and a point: what Number would read otherwise is no depth.
    for (const bad of ["0", "-1", "14.01", "14.0006", "deep", "1e400", "1e1", "0x10", "Infinity", "+5", "5 mm", "1.2.3"])
      expect(depthTyped(bad, 12), bad).toEqual({ refused: "From more than 0 to 14 mm." });
    // An agent's depth is held to the same.
    expect(depthsProblem(tied("pocket", [11], { "11": 14.0004 }), design, 12)).toBeNull();
    expect(depthsProblem(tied("pocket", [11], { "11": 14.0006 }), design, 12)).toMatch(/^The depth typed for shape 11 must be/);
  });

  it("is for a pocket's, a contour's or a drilling's shapes, not a pocket's on the part's outline or a chamfer's", () => {
    expect(takesDepth("pocket", feature())).toBe(true);
    expect(takesDepth("contour", feature({ kind: "outline" }))).toBe(true);
    expect(takesDepth("pocket", feature({ kind: "outline" }))).toBe(false);
    expect(takesDepth("drill", feature())).toBe(true);
    expect(takesDepth("drill", feature({ kind: "hole" }))).toBe(true);
    expect(takesDepth("chamfer", feature({ kind: "edge" }))).toBe(false);
    expect(takesDepth("pocket", undefined)).toBe(false);
    expect(depthsProblem(tied("pocket", [11, 12], { "12": 9 }), design, 12)).toBeNull();
    expect(depthsProblem(tied("contour", [13], { "13": 14 }), design, 12)).toBeNull();
    expect(depthsProblem(tied("pocket", [13], { "13": 5 }), design, 12)).toBe(
      "Shape 13 is the part's outline, and a pocket on it clears each level to its own floor: pick the levels to clear, with levels.",
    );
    expect(depthsProblem(tied("drill", [12], { "12": 5 }), design, 12)).toBeNull();
    expect(depthsProblem(tied("drill", [12], { "12": 14.5 }), design, 12)).toMatch(/^The depth typed for shape 12 must be/);
    expect(depthsProblem(tied("chamfer", [12], { "12": 5 }), design, 12)).toBe("A chamfer shapes each edge from its own top: it takes no depths typed. Type a bevel's width instead.");
    expect(depthsProblem(tied("pocket", [11], { "12": 5 }), design, 12)).toBe("Shape 12 is not among the step's shapes: name it in shapeIds too.");
    expect(depthsProblem(tied("contour", [13], { "13": 14.5 }), design, 12)).toBe(
      "The depth typed for shape 13 must be a number more than 0 and at most 14 mm, 2 mm past the stock's bottom.",
    );
    // A shape's id as the file has it, or the file would not open.
    for (const id of ["11.0", "+11", "011", " 11", "1.1e1", "0x0b", "-11"]) {
      expect(isShapeKey(id)).toBe(false);
      expect(depthsProblem(tied("pocket", [11], { [id]: 5 }), design, 12), id).toBe(`"${id}" is not a shape id: give each shape's id as a whole number, as "12".`);
    }
    expect(isShapeKey("__proto__")).toBe(false);
    expect(isShapeKey("0") && isShapeKey("12")).toBe(true);
  });

  it("shows in its field, once taken, what the step holds: the part's own where that or nothing was typed", () => {
    expect(fieldShows(9, 12.2, 12.2)).toBe("9");
    expect(fieldShows(12.2004, 12.2, 12.2)).toBe("12.2");
    expect(fieldShows(12.204, 12.2, 12.2)).toBe("12.204");
    expect(fieldShows(undefined, 12.2, 9)).toBe("12.2");
    expect(fieldShows(9.1256, 12.2, 12.2)).toBe("9.126");
    // Where the part has nothing to cut, emptied: what it showed.
    expect(fieldShows(undefined, null, 4)).toBe("4");
  });

  it("is taken from its field once, and what is no depth is said and, on leaving, put back", () => {
    const step = tied("contour", [12]);
    // Typed: the step with it.
    const typed = fieldTaken(step, 12, "9", "12.2", 12.2, 12.2, 12, false);
    expect(typed).toMatchObject({ text: "9", refused: null, change: { depth: 9 } });
    const held = typed.change!.step;
    expect(depthsOf(held)).toEqual({ "12": 9 });
    // Enter, then leaving the field: the second finds the step as typed, and does nothing.
    expect(fieldTaken(held, 12, "9", "12.2", 12.2, 12.2, 12, true)).toEqual({ text: "9", refused: null });
    expect(fieldTaken(held, 12, "9", "9", 12.2, 9, 12, true)).toEqual({ text: "9", refused: null });
    // The part's own typed again where none is typed: nothing to do.
    expect(fieldTaken(step, 12, "12.2004", "12.2", 12.2, 12.2, 12, false)).toEqual({ text: "12.2", refused: null });
    // No depth: said, kept to mend on Enter, put back on leaving.
    expect(fieldTaken(held, 12, "20", "9", 12.2, 9, 12, false)).toEqual({ text: "20", refused: "From more than 0 to 14 mm." });
    expect(fieldTaken(held, 12, "20", "9", 12.2, 9, 12, true)).toEqual({ text: "9", refused: "From more than 0 to 14 mm." });
    // Emptied: the part's own again.
    expect(fieldTaken(held, 12, "", "9", 12.2, 9, 12, true)).toMatchObject({ text: "12.2", change: { depth: undefined } });
  });

  it("is none where an agent types the part's own end, to the thousandth", () => {
    const step = tied("pocket", [11, 12], { "11": 9, "12": 12.2004 });
    const cuts: ShapeCut[] = [
      cut({ shape: 11, depth: 9, part: { depth: 9, through: false }, partEnd: 9 }),
      cut({ shape: 12, depth: 12.2004, through: true, part: { depth: null, through: true }, partEnd: 12.2 }),
    ];
    expect(depthsOf(withOwnDepthsDropped(step, cuts))).toEqual({});
    const kept = tied("pocket", [11, 12], { "11": 8, "12": 12.5 });
    expect(withOwnDepthsDropped(kept, cuts)).toBe(kept);
    // Where the part has nothing to cut, a depth typed is kept.
    const nothing = tied("pocket", [11], { "11": 4 });
    expect(withOwnDepthsDropped(nothing, [cut({ shape: 11, depth: 4, part: { depth: 4, through: false, nothing: true }, partEnd: 4 })])).toBe(nothing);
  });

  it("decides whether a tied contour goes right through, for a V-bit, as the core does", () => {
    const vbit = { kind: "v_bit" };
    // The way through, typed short of the bottom: a V-bit cuts it.
    const short = tied("contour", [12], { "12": 9 });
    expect(throughShapes(short, design, 12)).toEqual([]);
    expect(vbitProblem(short, design, vbit, 12)).toBeNull();
    // A pocket's shape, which the part does not take through, typed at the thickness or past it: no V-bit.
    for (const depth of [12, 13]) {
      const deep = tied("contour", [11], { "11": depth });
      expect(throughShapes(deep, design, 12)).toEqual([11]);
      expect(vbitProblem(deep, design, vbit, 12)).toBe("Shape 11 goes right through the stock, which a V-bit does not cut: choose an end mill, or take it out.");
    }
    // Without the thickness, as the part has it.
    expect(throughShapes(short, design)).toEqual([12]);
    // One typed through and one typed short: the one through alone is named.
    const both = tied("contour", [11, 12], { "11": 12.5, "12": 9 });
    expect(vbitProblem(both, design, vbit, 12)).toBe("Shape 11 goes right through the stock, which a V-bit does not cut: choose an end mill, or take it out.");
    expect(vbitProblem(tied("contour", [11, 12], { "11": 6, "12": 9 }), design, vbit, 12)).toBeNull();
  });

  it("goes with its shape wherever a shape leaves the step or the drawing", () => {
    const project = { ...newProject(), design, steps: [tied("pocket", [11, 12], { "11": 4, "12": 9 })] };
    expect(withDepthsPruned(project)).toBe(project);
    const fewer = { ...project, steps: [{ ...project.steps[0], regionIds: [11] }] };
    expect(depthsOf(withDepthsPruned(fewer).steps[0])).toEqual({ "11": 4 });
    const none = { ...project, steps: [{ ...project.steps[0], regionIds: [] }] };
    const pruned = withDepthsPruned(none).steps[0];
    expect(pruned.task.type === "pocket" && pruned.task.fromModel).toEqual({});
    // Through the store, as a click or an agent takes a shape out.
    const state = { ...initial, project, ready: true };
    const next = reducer(state, { type: "updateStep", id: project.steps[0].id, update: (j) => ({ ...j, regionIds: [12] }) });
    expect(depthsOf(next.project.steps[0])).toEqual({ "12": 9 });
  });
});

const cut = (extra: Partial<ShapeCut>): ShapeCut => ({ shape: 12, start: 0, depth: 5, through: false, end: 5, ...extra });

describe("the row of a shape that takes a depth", () => {
  it("has its end in a field, through rows their real number, and a start kept as text", () => {
    expect(rowEnd(cut({}))).toEqual({ value: 5, typed: false, own: 5 });
    expect(rowEnd(cut({ start: 6, depth: 11, end: 11 }))).toEqual({ from: "6 to", value: 11, typed: false, own: 11 });
    expect(rowEnd(cut({ depth: null, through: true, end: 12.2 }))).toEqual({ value: 12.2, chip: { text: "through" }, typed: false, own: 12.2 });
    // From an older core that does not say where a cut ends: no field.
    expect(rowEnd(cut({ end: undefined }))).toBeUndefined();
    const row = cutRow(cut({ start: 6, depth: 11, end: 11 }), feature({ top: 12 }), "pocket", 18);
    expect(row).toMatchObject({ text: "6 to 11 mm", end: { from: "6 to", value: 11 } });
    // A drilling's row has its field too; a chamfer's and a pocket's on the outline keep their words.
    expect(cutRow(cut({}), feature({ hole: { diameter: 6, end: "flat" } }), "drill", 18).end).toMatchObject({ value: 5, typed: false });
    expect(cutRow(cut({ width: 1 }), feature({ kind: "edge", edge: { side: "outside", width: 1, angle: 45 } }), "chamfer", 18).end).toBeUndefined();
    expect(cutRow(cut({}), feature({ kind: "outline" }), "pocket", 18).end).toBeUndefined();
    expect(cutRow(cut({}), feature({ kind: "outline" }), "contour", 18).end).toBeDefined();
  });

  it("with a depth typed, says so, gives the part's own beside it, and a cut through typed short is not through", () => {
    const short = cut({ depth: 9, end: 9, part: { depth: null, through: true }, partEnd: 12.2 });
    expect(rowEnd(short)).toEqual({ value: 9, chip: { text: "not through", warn: true }, typed: true, own: 12.2 });
    expect(ownWords(12.2)).toBe("Part's: 12.2");
    const row = cutRow(short, feature({ floor: 0, top: 18 }), "contour", 18);
    expect(row.title).toContain("Cut to 9 mm, the depth typed.");
    expect(row.title).toContain("not cut free, and has no tabs");
    // Typed past the bottom: through still.
    const past = cut({ depth: 12.5, through: true, end: 12.5, part: { depth: null, through: true }, partEnd: 12.2 });
    expect(rowEnd(past)).toEqual({ value: 12.5, chip: { text: "through" }, typed: true, own: 12.2 });
    expect(cutRow(past, feature({ floor: 0, top: 18 }), "contour", 12).title).toContain("Cut right through to 12.5 mm, the depth typed.");
    // Typed above where it starts: nothing to cut, the field kept to mend it.
    const none = cut({ start: 6, depth: 5, end: 5, nothingToCut: "Shape 12 has nothing to cut.", part: { depth: 11, through: false }, partEnd: 11 });
    expect(cutRow(none, feature({ top: 12 }), "pocket", 18)).toMatchObject({ nothing: true, end: { value: 5, chip: { text: "nothing to cut", warn: true }, typed: true, own: 11 } });
    // Where the part alone has nothing to cut.
    expect(rowEnd(cut({ depth: 4, part: { depth: 3, through: false, nothing: true } }))?.own).toBeNull();
    expect(ownWords(null)).toBe("Part's: none");
    // Not typed, nothing to cut: words alone.
    expect(cutRow(cut({ nothingToCut: "Shape 12 has nothing to cut." }), feature(), "pocket", 18).end).toBeUndefined();
  });

  it("says what it was cut to when last generated after the field", () => {
    const row = cutRow(cut({ depth: 9, end: 9, part: { depth: 11, through: false }, partEnd: 11, recorded: [0, 9], was: [0, 11] }), feature(), "pocket", 18);
    expect(row).toMatchObject({ changed: true, after: "was 11", text: "0 to 9 mm, was 11" });
  });

  it("is the row brought into view when its shape or its level is pointed at", () => {
    expect(hotRowSelector({ shape: 12 })).toBe('tr[data-shape="12"]:not([data-key])');
    expect(hotRowSelector({ shape: 13, key: "area@high" })).toBe('tr[data-shape="13"][data-key="area@high"]');
  });

  it("is brought into view by its panel's own scrolling, as little as it takes", () => {
    const box = { top: 100, bottom: 400 };
    // Seen whole: nothing moves.
    expect(scrollToSee({ top: 200, bottom: 230 }, box, 50, 40)).toBeNull();
    // Above: up by what it takes, never past the top.
    expect(scrollToSee({ top: 110, bottom: 140 }, box, 50, 40)).toBe(20);
    expect(scrollToSee({ top: 20, bottom: 50 }, box, 50, 40)).toBe(0);
    // Below: down by what it takes.
    expect(scrollToSee({ top: 380, bottom: 410 }, box, 50, 40)).toBe(100);
    // Higher than the box: its top at the box's top.
    expect(scrollToSee({ top: 300, bottom: 700 }, box, 50, 40)).toBe(210);
    expect(scrollToSee({ top: 140, bottom: 700 }, box, 50, 40)).toBeNull();
  });

  it("is lit while its shape, and only its shape, is pointed at", () => {
    expect(isHot({ shape: 12 }, 12)).toBe(true);
    expect(isHot({ shape: 12 }, 11)).toBe(false);
    expect(isHot({ shape: 12, key: "area@1" }, 12)).toBe(false);
    expect(isHot({ shape: 12, key: "area@1" }, 12, "area@1")).toBe(true);
    expect(isHot(null, 12)).toBe(false);
  });
});

describe("a depth typed since the step was last generated", () => {
  it("is a change, and reads as what it was cut to then", () => {
    // Through as the part has it then, typed past the bottom now.
    const typedNow = cut({ depth: 12.5, through: true, recorded: [0, 12.5], part: { depth: null, through: true }, was: [0, 12], wasThrough: true });
    expect(wasWords(typedNow)?.text).toBe("was through");
    // Typed past the bottom then, deeper now.
    const deeper = cut({ depth: 13, through: true, recorded: [0, 13], part: { depth: null, through: true }, was: [0, 12.5], wasThrough: true, wasPast: 0.5 });
    expect(wasWords(deeper)?.text).toBe("was 12.5");
    expect(wasWords(deeper)?.title).toContain("was cut 12.5 mm, right through:");
    // Typed then, the part's own now.
    const own = cut({ depth: null, through: true, recorded: [0, 12], was: [0, 12.5], wasThrough: true, wasPast: 0.5 });
    expect(wasWords(own)?.text).toBe("was 12.5");
    // Through then as the part has it, typed short now.
    expect(wasWords(cut({ depth: 9, recorded: [0, 9], part: { depth: null, through: true }, was: [0, 12], wasThrough: true }))?.text).toBe("was through");
    // For agents, the depth beside "through", then and now.
    expect(changedSinceBuilt([deeper, typedNow, own])).toEqual([
      { shape: 12, was: { from: 0, to: "through", depth: 12.5 }, now: { from: 0, to: "through", depth: 13 } },
      { shape: 12, was: { from: 0, to: "through" }, now: { from: 0, to: "through", depth: 12.5 } },
      { shape: 12, was: { from: 0, to: "through", depth: 12.5 }, now: { from: 0, to: "through" } },
    ]);
  });
});
