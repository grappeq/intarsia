import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, Feature, Step, StepType } from "../core/types";
import { newProject, newStep } from "../state/model";
import { initial, reducer } from "../state/store";
import { alikeGroups, alikeOf, alikeOffers, alikeToAdd, alikeWords, focusAfterTakeOut, focusOnRender, focusWhenChanged, isAlike, outlineSize, rowHeld, tableRows, withShapesAdded } from "./alike";
import { sameTargets, targetOf, targetShapes, withShapeTakenOut } from "./levels";
import { isHot } from "./cuts";
import { tieOf, withTie } from "./tie";

const setup = newProject().setup;
const square = (x: number, y: number, s: number): [number, number][] => [[x, y], [x + s, y], [x + s, y + s], [x, y + s]];
const region = (id: number, feature: Partial<Feature> | undefined, ring = square(id * 20, 0, 4)): DesignRegion => ({ id, outer: ring, holes: [], ...(feature ? { feature: { model: 1, key: `k${id}`, kind: "hole", floor: 3, top: 10, ...feature } } : {}) });
const hole = (id: number, extra: Partial<Feature> = {}, d = 6, end: "through" | "flat" | "point" = "flat") => region(id, { hole: { diameter: d, end }, ...extra });
const edge = (id: number, width: number, extra: Partial<Feature["edge"]> = {}, ring = square(id * 20, 0, 4)) =>
  region(id, { kind: "edge", edge: { side: "outside", width, angle: 45, ...extra } }, ring);
const design = (regions: DesignRegion[]): Design => ({ sourceName: "", width: 300, height: 100, scale: 1, mirror: false, regions, models: [{ id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [0, 0], size: [80, 60, 12] }] });
const tied = (type: StepType, ids: number[], tie = {}): Step => withTie(newStep(type, ids, [], setup), tie);

describe("shapes alike", () => {
  it("holes: the same diameter, depth and bottom, to 0.01 mm", () => {
    expect(isAlike(hole(1), hole(2))).toBe(true);
    expect(isAlike(hole(1), hole(2, {}, 6.009))).toBe(true);
    expect(isAlike(hole(1), hole(2, {}, 6.02))).toBe(false);
    expect(isAlike(hole(1), hole(2, { floor: 4 }))).toBe(false);
    expect(isAlike(hole(1), hole(2, {}, 6, "point"))).toBe(false);
  });
  it("holes: two right through are alike whatever the floor, one through and one blind are not", () => {
    expect(isAlike(hole(1, { floor: 0 }, 6, "through"), hole(2, { floor: 0, top: 8 }, 6, "through"))).toBe(true);
    expect(isAlike(hole(1, { floor: 0 }, 6, "through"), hole(2, {}, 6, "flat"))).toBe(false);
  });
  it("holes: points need the same angle", () => {
    const point = (id: number, angle: number) => region(id, { hole: { diameter: 6, end: "point", angle } });
    expect(isAlike(point(1, 118), point(2, 118.005))).toBe(true);
    expect(isAlike(point(1, 118), point(2, 120))).toBe(false);
  });
  it("edges: the same width, side, angle and size of outline", () => {
    expect(isAlike(edge(1, 1.5), edge(2, 1.5))).toBe(true);
    expect(isAlike(edge(1, 1.5), edge(2, 1.6))).toBe(false);
    expect(isAlike(edge(1, 1.5), edge(2, 1.5, { side: "inside" }))).toBe(false);
    expect(isAlike(edge(1, 1.5), edge(2, 1.5, { angle: 30 }))).toBe(false);
    expect(isAlike(edge(1, 1.5), edge(2, 1.5, {}, square(40, 0, 5)))).toBe(false);
    expect(isAlike(edge(1, 1.5, { angle: undefined, radius: 1 }), edge(2, 1.5, { angle: undefined, radius: 1 }))).toBe(true);
  });
  it("edges: a turned copy of the outline is alike", () => {
    const diamond: [number, number][] = [[10, 0], [14, 4], [10, 8], [6, 4]];
    expect(isAlike(edge(1, 1, {}, square(0, 0, Math.SQRT2 * 4)), edge(2, 1, {}, diamond))).toBe(true);
    expect(outlineSize(edge(1, 1, {}, square(0, 0, 4)))).toEqual({ length: 16, area: 16 });
  });
  it("outlines, areas and surfaces are never alike, nor shapes of different parts, lost or drawn ones", () => {
    for (const kind of ["outline", "area", "surface"] as const) expect(isAlike(region(1, { kind }), region(2, { kind }))).toBe(false);
    expect(isAlike(hole(1), { ...hole(2), feature: { ...hole(2).feature!, model: 2 } })).toBe(false);
    expect(isAlike(hole(1), hole(2, { lost: true }))).toBe(false);
    expect(isAlike(hole(1), { id: 2, outer: [], holes: [] })).toBe(false);
  });
  it("alikeOf lists the others in id order", () => {
    const regions = [hole(5), hole(2), hole(9, {}, 8), hole(7), edge(3, 1)];
    expect(alikeOf(regions, 5)).toEqual([2, 7]);
    expect(alikeOf(regions, 9)).toEqual([]);
    expect(alikeOf(regions, 3)).toEqual([]);
    expect(alikeOf(regions, 99)).toEqual([]);
  });
});

describe("what a step can add", () => {
  const regions = [hole(1), hole(2), hole(3), hole(4), hole(5), hole(6), hole(7, {}, 9), { id: 0, outer: [], holes: [] }];
  const d = design(regions);
  it("is the alike shapes not yet picked, that the step takes", () => {
    expect(alikeToAdd(tied("drill", [1]), d, 1)).toEqual([2, 3, 4, 5, 6]);
    expect(alikeToAdd(tied("drill", [1, 2]), d, 1)).toEqual([3, 4, 5, 6]);
    expect(alikeToAdd(tied("drill", [7]), d, 7)).toEqual([]);
  });
  it("leaves out a lost one and one the step refuses (an inlay takes a drawn shape only)", () => {
    const withLost = design([hole(1), hole(2, { lost: true }), hole(3)]);
    expect(alikeToAdd(tied("drill", [1]), withLost, 1)).toEqual([3]);
    expect(alikeToAdd(newStep("vcarve", [1], [], setup), d, 1)).toEqual([]);
  });
  it("offers a group once, on the first picked shape", () => {
    const offers = alikeOffers(tied("drill", [1, 2, 3, 4]), d);
    expect([...offers]).toEqual([[1, [5, 6]]]);
    expect([...alikeOffers(tied("drill", [1, 2, 3, 4, 5, 6]), d)]).toEqual([]);
    const two = design([hole(1), hole(2), hole(3, {}, 9), hole(4, {}, 9), hole(5)]);
    expect([...alikeOffers(tied("drill", [3, 1]), two)]).toEqual([[3, [4]], [1, [2, 5]]]);
  });
  it("adds them all as clicks add them, and ties a step", () => {
    const step = withShapesAdded(tied("drill", [1]), d, [2, 3, 0]);
    expect(step.regionIds).toEqual([1, 2, 3]);
    expect(tieOf(step)).toEqual({});
    expect(withShapesAdded(step, d, [2])).toBe(step);
  });
  it("is one change of the project in the store, one dispatch", () => {
    const state = { ...initial, project: { ...newProject(), design: d, steps: [tied("drill", [1])] }, activeStepId: tied("drill", [1]).id };
    const id = state.project.steps[0].id;
    const after = reducer(state, { type: "updateStep", id, update: (j) => withShapesAdded(j, d, [2, 3]) });
    expect(after.project.steps[0].regionIds).toEqual([1, 2, 3]);
    expect(after.project.steps).toHaveLength(1);
  });
  it("says what its button says", () => {
    expect(alikeWords(3, 7)).toEqual({ label: "+ 3 alike", title: "Add the 3 other shapes like this one", aria: "Add the 3 shapes like shape 7" });
    expect(alikeWords(1, 7).aria).toBe("Add the 1 shape like shape 7");
    expect(alikeWords(1).title).toBe("Add the 1 other shape like this one");
  });
});

describe("a shape taken out of a step", () => {
  const d = design([hole(1), hole(2), region(3, { kind: "outline", floor: 0 })]);
  it("takes its id, its depth typed and its levels, and keeps the others", () => {
    const step = tied("pocket", [1, 2, 3], { depths: { "1": 4, "2": 5 }, levels: { "3": ["a", "b"] }, leave: 1 });
    const out = withShapeTakenOut(step, d, 1);
    expect(out.regionIds).toEqual([2, 3]);
    expect(tieOf(out)).toEqual({ depths: { "2": 5 }, levels: { "3": ["a", "b"] }, leave: 1 });
    const outline = withShapeTakenOut(step, d, 3);
    expect(tieOf(outline)).toEqual({ depths: { "1": 4, "2": 5 }, leave: 1 });
  });
  it("leaves the step tied when the last goes, and drops depths from the file", () => {
    const out = withShapeTakenOut(tied("pocket", [1], { depths: { "1": 4 } }), d, 1);
    expect(out.regionIds).toEqual([]);
    expect(tieOf(out)).toEqual({});
  });
  it("takes a shape the drawing no longer has, and is the step itself where it holds none", () => {
    const step = tied("drill", [1, 42]);
    expect(withShapeTakenOut(step, d, 42).regionIds).toEqual([1]);
    expect(withShapeTakenOut(step, d, 2)).toBe(step);
    expect(withShapeTakenOut(step, null, 1).regionIds).toEqual([42]);
  });
});

describe("what is pointed at, of several shapes", () => {
  it("holds the first shape and the others beside it", () => {
    expect(targetOf([])).toBeNull();
    expect(targetOf([4])).toEqual({ shape: 4 });
    expect(targetOf([4, 5, 6])).toEqual({ shape: 4, also: [5, 6] });
    expect(targetShapes(targetOf([4, 5, 6]))).toEqual([4, 5, 6]);
    expect(targetShapes({ shape: 4, key: "k" })).toEqual([]);
    expect(targetShapes(null)).toEqual([]);
  });
  it("is the same target only with the same shapes beside it", () => {
    expect(sameTargets(targetOf([4, 5]), targetOf([4, 5]))).toBe(true);
    expect(sameTargets(targetOf([4, 5]), targetOf([4, 6]))).toBe(false);
    expect(sameTargets(targetOf([4, 5]), { shape: 4 })).toBe(false);
    expect(sameTargets(null, null)).toBe(true);
    expect(sameTargets(null, { shape: 1 })).toBe(false);
  });
  it("lights no row as a single shape", () => {
    expect(isHot({ shape: 4 }, 4)).toBe(true);
    expect(isHot(targetOf([4, 5]), 4)).toBe(false);
  });
  it("is held by the store, a new set replacing the old", () => {
    const a = reducer(initial, { type: "hoverTarget", target: targetOf([4, 5]) });
    expect(a.hovered).toEqual({ shape: 4, also: [5] });
    expect(reducer(a, { type: "hoverTarget", target: targetOf([4, 5]) })).toBe(a);
    expect(reducer(a, { type: "hoverTarget", target: targetOf([4, 6]) }).hovered).toEqual({ shape: 4, also: [6] });
    expect(reducer(a, { type: "hoverTarget", target: null }).hovered).toBeNull();
  });
});

describe("alike, measured once", () => {
  const mixed = [
    hole(1), hole(2), hole(3, {}, 6.008), hole(4, {}, 6.016), hole(5, {}, 9), hole(6, { floor: 0 }, 6, "through"), hole(7, { floor: 0, top: 9 }, 6, "through"),
    edge(8, 1.5), edge(9, 1.5), edge(10, 2), edge(11, 1.5, { side: "inside" }),
    region(12, { kind: "outline" }), region(13, { kind: "outline" }), { id: 14, outer: [], holes: [] }, hole(15, { lost: true }),
  ];
  it("gives what the pairs give, chains included (3 is alike 2 and 4 but 2 is not alike 4)", () => {
    const groups = alikeGroups(mixed);
    for (const r of mixed) expect(groups.get(r.id) ?? []).toEqual(alikeOf(mixed, r.id));
    expect(groups.get(2)).toEqual([1, 3]);
    expect(groups.get(3)).toEqual([1, 2, 4]);
    expect(groups.has(12)).toBe(false);
  });
  it("is quicker for 1500 like edges than taking them pair by pair", () => {
    const many = Array.from({ length: 1500 }, (_, n) => edge(n + 1, 1.5, {}, square(n * 20, 0, 4)));
    const timed = (work: () => void) => {
      const began = performance.now();
      work();
      return performance.now() - began;
    };
    expect(alikeGroups(many).get(1)).toHaveLength(1499);
    // Held against the pairs' way on the same list, run beside it, and not against the clock: the check runs these tests beside
    // the core's, where a second is not a second. Alone it takes about a third of the pairs' time; the best of three is taken.
    const took = Math.min(...[0, 1, 2].map(() => timed(() => alikeGroups(many))));
    const pairs = timed(() => many.forEach((r) => alikeOf(many, r.id)));
    expect(took).toBeLessThan(pairs);
  });
  it("lets a step's offers use it", () => {
    expect([...alikeOffers(tied("chamfer", [8]), design(mixed))]).toEqual([[8, [9]]]);
  });
});

describe("the size of an outline", () => {
  const rect = (id: number, w: number, h: number) => edge(id, 1, {}, [[0, 0], [w, 0], [w, h], [0, h]]);
  it("is judged by what a 0.01 mm change makes of the area, not by 0.01 mm squared", () => {
    expect(isAlike(rect(1, 100, 50), rect(2, 100, 50.004))).toBe(true);
    expect(isAlike(rect(1, 100, 50), rect(2, 100, 50.1))).toBe(false);
    expect(isAlike(rect(1, 100, 50), rect(2, 100, 50.02))).toBe(false);
  });
  it("counts for a counterbore, an area with a round hole: the same hole in another outline is not alike", () => {
    const bore = (id: number, w: number) => ({ ...region(id, { kind: "area", hole: { diameter: 6, end: "flat" } }, square(id * 20, 0, w)) });
    expect(isAlike(bore(1, 10), bore(2, 10))).toBe(true);
    expect(isAlike(bore(1, 10), bore(2, 12))).toBe(false);
  });
});

describe("where the focus goes when a row is taken out", () => {
  const rows = (...ids: number[]) => ids.map((shape) => ({ shape }));
  it("is the next row, the one before for the last, and none when no row is left", () => {
    expect(focusAfterTakeOut(rows(4, 5, 6), { shape: 4 })).toEqual({ shape: 5 });
    expect(focusAfterTakeOut(rows(4, 5, 6), { shape: 5 })).toEqual({ shape: 6 });
    expect(focusAfterTakeOut(rows(4, 5, 6), { shape: 6 })).toEqual({ shape: 5 });
    expect(focusAfterTakeOut(rows(4), { shape: 4 })).toBeNull();
    expect(focusAfterTakeOut([], { shape: 4 })).toBeNull();
    expect(focusAfterTakeOut(rows(4, 5), { shape: 9 })).toEqual({ shape: 4 });
  });

  // A part's outline, shape 1, of three levels, with two picked, and a hole, shape 2.
  const area = (key: string, floor: number) => ({ key, floor, outer: square(0, 0, 10 - floor) });
  const levelled = design([region(1, { kind: "outline", floor: 0, areas: [area("a", 6), area("b", 3), area("c", 0)] }), hole(2)]);
  const pocket = tied("pocket", [1, 2], { levels: { "1": ["a", "b"] } });

  it("goes over the levels of a part as over its shapes: a level row has its place among the rows", () => {
    const table = tableRows(pocket, levelled, [1, 2]);
    expect(table).toEqual([{ shape: 1 }, { shape: 1, key: "a" }, { shape: 1, key: "b" }, { shape: 2 }]);
    // The first level taken out: the next level gets the focus.
    expect(focusAfterTakeOut(table, { shape: 1, key: "a" })).toEqual({ shape: 1, key: "b" });
    // The last level: the next shape.
    expect(focusAfterTakeOut(table, { shape: 1, key: "b" })).toEqual({ shape: 2 });
    // A shape taken out takes its levels with it: the focus goes past them.
    expect(focusAfterTakeOut(table, { shape: 1 }, (row) => row.shape !== 1)).toEqual({ shape: 2 });
    expect(focusAfterTakeOut(table, { shape: 2 })).toEqual({ shape: 1, key: "b" });
  });

  it("goes past an outline that goes with its last level", () => {
    const one = tied("pocket", [1, 2], { levels: { "1": ["a"] } });
    const table = tableRows(one, levelled, [1, 2]);
    const after = { ...one, regionIds: [2] };
    expect(rowHeld(after, levelled, { shape: 1 })).toBe(false);
    expect(rowHeld(after, levelled, { shape: 2 })).toBe(true);
    expect(rowHeld(one, levelled, { shape: 1, key: "a" })).toBe(true);
    expect(rowHeld(one, levelled, { shape: 1, key: "b" })).toBe(false);
    expect(focusAfterTakeOut(table, { shape: 1, key: "a" }, (row) => rowHeld(after, levelled, row))).toEqual({ shape: 2 });
    // The outline the last: the focus has nowhere to go but the heading.
    const alone = tied("pocket", [1], { levels: { "1": ["a"] } });
    expect(focusAfterTakeOut(tableRows(alone, levelled, [1]), { shape: 1, key: "a" }, (row) => rowHeld({ ...alone, regionIds: [] }, levelled, row))).toBeNull();
  });

  it("moves only once the step is seen changed, and a change that changes nothing moves it on no later render", () => {
    const step = tied("pocket", [1, 2]);
    const after = { ...step, regionIds: [2] };
    // A change: the render that shows it moves the focus; one before it, the step as it was, drops it.
    const waiting = focusWhenChanged({ shape: 2 }, step, after);
    expect(waiting).toEqual({ row: { shape: 2 }, from: step });
    expect(focusOnRender(waiting, after)).toEqual({ row: { shape: 2 } });
    expect(focusOnRender(waiting, step)).toBeNull();
    // Nothing changed: nothing waits, and nothing moves however the page renders after.
    expect(focusWhenChanged({ shape: 2 }, step, step)).toBeNull();
    expect(focusOnRender(null, after)).toBeNull();
    // Taken out where it is not there: the same step, so no focus waits.
    expect(focusWhenChanged(null, step, withShapeTakenOut(step, null, 9))).toBeNull();
    // The heading, where no row is left.
    expect(focusOnRender(focusWhenChanged(null, step, after), after)).toEqual({ row: null });
  });
});

describe("plain edges alike", () => {
  const plain = (id: number, side: "inside" | "outside" = "inside", size = 4, extra: Partial<Feature> = {}) => region(id, { kind: "edge", edge: { side, width: 0 }, ...extra }, square(id * 20, 0, size));

  it("are of the same side, size of outline and height, and never alike to a bevelled edge", () => {
    expect(isAlike(plain(1), plain(2))).toBe(true);
    expect(isAlike(plain(1), plain(2, "outside"))).toBe(false);
    expect(isAlike(plain(1), plain(2, "inside", 5))).toBe(false);
    // At another height: its bevel reaches another depth, and may be another width at most.
    expect(isAlike(plain(1), plain(2, "inside", 4, { floor: 5, top: 5 }))).toBe(false);
    expect(isAlike(plain(1, "inside", 4, { floor: 5, top: 5 }), plain(2, "inside", 4, { floor: 5.005, top: 5.005 }))).toBe(true);
    expect(isAlike(plain(1), edge(2, 0.001, { side: "inside" }))).toBe(false);
    expect(isAlike(plain(1), edge(2, 1, { side: "inside" }))).toBe(false);
    expect(isAlike(plain(1), region(2, { kind: "edge", edge: { side: "inside", width: 0, radius: 1 } }))).toBe(false);
  });

  it("are offered in a chamfer, and are not added to a drilling", () => {
    const d = design([plain(1), plain(2), plain(3), edge(4, 1), hole(5)]);
    expect([...alikeOffers(tied("chamfer", [1, 4]), d)]).toEqual([[1, [2, 3]]]);
    expect(alikeToAdd(tied("chamfer", [1]), d, 1)).toEqual([2, 3]);
    expect(alikeToAdd(tied("drill", [1]), d, 1)).toEqual([]);
  });
});

describe("bevels along part of an edge alike", () => {
  // Two squares of 4 mm (the same rim), a stretch of one edge, 4 mm, or of two, 6 mm.
  const part = (id: number, along: { from: number; to: number }, extra: Partial<NonNullable<Feature["edge"]>> = {}, size = 4) => edge(id, 1.5, { along, ...extra }, square(id * 20, 0, size));

  it("are of the same side, kind, width and height, a rim of the same size and a stretch as long", () => {
    expect(isAlike(part(1, { from: 0, to: 1 }), part(2, { from: 2, to: 3 }))).toBe(true);
    expect(isAlike(part(1, { from: 0, to: 1 }), part(2, { from: 0, to: 1.0001 }))).toBe(true);
    expect(isAlike(part(1, { from: 0, to: 1 }), part(2, { from: 0, to: 1.5 }))).toBe(false);
    expect(isAlike(part(1, { from: 0, to: 1 }), part(2, { from: 0, to: 1 }, { side: "inside" }))).toBe(false);
    expect(isAlike(part(1, { from: 0, to: 1 }), part(2, { from: 0, to: 1 }, { angle: 30 }))).toBe(false);
    expect(isAlike(part(1, { from: 0, to: 1 }), part(2, { from: 0, to: 1.25 }, {}, 5))).toBe(false);
  });

  it("are never alike to a bevel all the way round, even of the same width", () => {
    expect(isAlike(part(1, { from: 0, to: 1 }), edge(2, 1.5))).toBe(false);
    expect(isAlike(edge(2, 1.5), part(1, { from: 0, to: 1 }))).toBe(false);
  });

  it("are offered in a chamfer to one another", () => {
    const d = design([part(1, { from: 0, to: 1 }), part(2, { from: 1, to: 2 }), part(3, { from: 0, to: 2 }), edge(4, 1.5)]);
    expect(alikeToAdd(tied("chamfer", [1]), d, 1)).toEqual([2]);
  });
});

describe("holes of a direction on the 4th axis", () => {
  it("are alike to those of the same angle alone", () => {
    const at = (id: number, mark: string) => hole(id, { key: `${mark}hole@${id}` });
    expect(isAlike(at(1, "a30:"), at(2, "a30:"))).toBe(true);
    expect(isAlike(at(1, "a30:"), at(2, "a45:"))).toBe(false);
    expect(isAlike(at(1, "a30:"), at(2, ""))).toBe(false);
    expect([...alikeGroups([at(1, "a30:"), at(2, ""), at(3, "a30:")])]).toEqual([[1, [3]], [3, [1]]]);
  });
});
