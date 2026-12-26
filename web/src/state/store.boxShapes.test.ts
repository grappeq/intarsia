// A box dragged with Shift over the drawing while shapes are picked, through the app's reducer: into the selection with nothing
// open, into the step open, and the line that says what was left out.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, FlatArea, PlacedModel, Project, Ring, Step } from "../core/types";
import { MIXED, tieOf } from "../model/tie";
import { newProject, newStep } from "./model";
import { bandShapes } from "./press";
import { counted } from "../util/counted";
import { initial as start, reducer, type Action, type AppState } from "./store";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const bracket: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [100, 0], size: [80, 60, 12] };
const AREAS: FlatArea[] = [
  { key: "area@high", outer: square(100, 0, 140, 60), floor: 9 },
  { key: "area@low", outer: square(140, 0, 180, 60), floor: 5, top: 9 },
];
const drawn = (id: number, x: number, extra: Partial<DesignRegion> = {}): DesignRegion => ({ id, layer: 0, outer: square(x, 0, x + 10, 10), holes: [], ...extra });
// Drawn: 1 and 2, a line 3, and 4 on a hidden layer. The part's: its outline 11, a hole 12, a plain edge 13 and a shape lost 14.
const REGIONS: DesignRegion[] = [
  drawn(1, 0),
  drawn(2, 20),
  drawn(3, 40, { open: true }),
  drawn(4, 60, { layer: 2 }),
  { id: 11, layer: 1, outer: square(100, 0, 180, 60), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: AREAS } },
  { id: 12, layer: 1, outer: square(110, 10, 115, 15), holes: [], feature: { model: 1, key: "hole@1", kind: "hole", floor: 0, top: 12, hole: { diameter: 5 } } as DesignRegion["feature"] },
  { id: 13, layer: 1, outer: square(110, 10, 115, 15), holes: [], feature: { model: 1, key: "plain@1", kind: "edge", floor: 12, top: 12, edge: { side: "inside", width: 0 } } },
  { id: 14, layer: 1, outer: square(150, 10, 155, 15), holes: [], feature: { model: 1, key: "area@gone", kind: "area", floor: 3, lost: true } },
];
const design = (extra: Partial<Design> = {}): Design => ({
  sourceName: "",
  width: 200,
  height: 100,
  scale: 1,
  mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }, { id: 2, name: "Hidden", hidden: true }],
  regions: REGIONS,
  models: [bracket],
  ...extra,
});

const step = (type: Parameters<typeof newStep>[0], regionIds: number[] = [], fromModel?: object, id = "s"): Step => {
  const blank = newStep(type, regionIds, [], newProject("x").setup);
  return { ...blank, id, task: { ...blank.task, ...(fromModel ? { fromModel } : {}) } } as Step;
};
function opened(steps: Step[] = [], active: string | null = null): AppState {
  const project: Project = { ...newProject("Box"), design: design(), steps };
  const loaded = reducer(start, {
    type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
    project, projects: [], folders: [], route: null,
  } as Action);
  return active ? reducer(loaded, { type: "setActiveStep", id: active }) : loaded;
}
const box = (state: AppState, ...ids: number[]) => reducer(state, { type: "boxShapes", ids });
const has = (state: AppState) => state.project.steps[0].regionIds;
const said = (state: AppState) => state.notice?.text ?? null;

describe("the shapes in a box", () => {
  it("are those wholly inside it, a part's by themselves too, whichever way it is dragged", () => {
    // In the picture Y runs down from the stock's top, 100 up.
    expect(bandShapes(design(), [-1, 85, 35, 101])).toEqual([1, 2]);
    expect(bandShapes(design(), [35, 101, -1, 85])).toEqual([1, 2]);
    // The second is only touched.
    expect(bandShapes(design(), [-1, 85, 25, 101])).toEqual([1]);
    // Within the part's outline: its hole and that hole's edge, not the outline.
    expect(bandShapes(design(), [105, 80, 120, 95])).toEqual([12, 13]);
  });

  it("are found where they lie on the stock in a drawing that is scaled and mirrored", () => {
    const d = design({ width: 100, height: 50, scale: 2, mirror: true, regions: [drawn(1, 0)] });
    expect(bandShapes(d, [179, 79, 201, 101])).toEqual([1]);
    expect(bandShapes(d, [-1, 79, 21, 101])).toEqual([]);
  });
});

describe("a box with nothing open", () => {
  it("adds what is in it to the selection and takes nothing away", () => {
    const one = reducer(opened(), { type: "clickRegion", id: 2 });
    const state = box(one, 1, 2, 3);
    expect(state.selection).toEqual([2, 1, 3]);
    expect(said(state)).toBeNull();
    expect(box(state).selection).toEqual([2, 1, 3]);
  });

  it("selects a shape that has an inlay and does not open the inlay", () => {
    const state = box(opened([step("vcarve", [1])]), 1, 2);
    expect(state.selection).toEqual([1, 2]);
    expect(state.activeStepId).toBeNull();
  });

  it("passes over shapes on a hidden layer and a part's plain edges, and says which are lost", () => {
    const state = box(opened(), 4, 12, 13, 14);
    expect(state.selection).toEqual([12]);
    expect(said(state)).toBe("Left out: 1 shape lost from its part.");
  });

  it("takes shapes on a locked layer, which is locked only while the drawing is edited", () => {
    const state = opened();
    const layers = design().layers!.map((layer) => (layer.id === 0 ? { ...layer, locked: true } : layer));
    expect(box({ ...state, project: { ...state.project, design: design({ layers }) } }, 1, 2).selection).toEqual([1, 2]);
  });

  it("makes a part whole that was picked by one of its levels", () => {
    const level = reducer(opened(), { type: "clickLevel", shape: 11, key: "area@low" });
    expect(level.selectedLevels).toEqual({ "11": ["area@low"] });
    const state = box(level, 11);
    expect(state.selection).toEqual([11]);
    expect(state.selectedLevels).toEqual({});
    // A box round something else leaves the level as it is picked.
    expect(box(level, 1).selectedLevels).toEqual({ "11": ["area@low"] });
  });

  it("does nothing while the drawing is edited", () => {
    const editing = reducer(opened(), { type: "setArranging", on: true });
    expect(box(editing, 1, 2)).toBe(editing);
  });
});

describe("a box with a step open", () => {
  it("puts in what is in it and takes out nothing the step has", () => {
    const state = box(opened([step("pocket", [2])], "s"), 1, 2);
    expect(has(state)).toEqual([2, 1]);
    expect(state.selection).toEqual([]);
    expect(said(state)).toBeNull();
  });

  it("changes nothing where the step has it all already, or the box is empty", () => {
    const state = opened([step("pocket", [1, 2])], "s");
    expect(box(state, 1, 2)).toBe(state);
    expect(box(state)).toBe(state);
  });

  it("puts lines into a contour alone, and says they were left out of another", () => {
    expect(has(box(opened([step("contour")], "s"), 1, 3))).toEqual([1, 3]);
    const state = box(opened([step("pocket")], "s"), 1, 3);
    expect(has(state)).toEqual([1]);
    expect(said(state)).toBe("Left out: 1 open line.");
  });

  it("leaves out of an inlay a part's shapes and those of another inlay, but not of an operation", () => {
    const other = step("vcarve", [2], undefined, "other");
    const state = box(opened([step("vcarve"), other], "s"), 1, 2, 11, 12);
    expect(has(state)).toEqual([1]);
    expect(said(state)).toBe("Left out: 1 shape of another inlay, 2 shapes of a part.");
    expect(has(box(opened([step("pocket"), other], "s"), 1, 2))).toEqual([1, 2]);
  });

  it("ties an empty operation to the part whose shapes are in it, and one of drawn shapes not", () => {
    const part = box(opened([step("pocket")], "s"), 11);
    expect(has(part)).toEqual([11]);
    expect(tieOf(part.project.steps[0])).toBeDefined();
    const plain = box(opened([step("pocket", [], {})], "s"), 1);
    expect(has(plain)).toEqual([1]);
    expect(tieOf(plain.project.steps[0])).toBeUndefined();
  });

  it("round drawn shapes and a part's takes the kind the step has, and neither where it has none", () => {
    const onDrawn = box(opened([step("pocket", [1])], "s"), 1, 2, 11);
    expect(has(onDrawn)).toEqual([1, 2]);
    expect(said(onDrawn)).toBe("Left out: 1 shape of a part.");
    const onPart = box(opened([step("pocket", [12], {})], "s"), 1, 2, 11);
    expect(has(onPart)).toEqual([12, 11]);
    expect(said(onPart)).toBe("Left out: 2 drawn shapes.");
    const none = box(opened([step("pocket")], "s"), 1, 11);
    expect(has(none)).toEqual([]);
    expect(said(none)).toBe(MIXED);
  });

  it("round a part takes the shapes the step cuts, and says so only where it cuts none of them", () => {
    const drill = box(opened([step("drill")], "s"), 11, 12, 13);
    expect(has(drill)).toEqual([12]);
    expect(said(drill)).toBeNull();
    const none = box(opened([step("drill")], "s"), 11);
    expect(has(none)).toEqual([]);
    expect(said(none)).toBe("Left out: 1 shape this step does not cut.");
    // A plain edge is there to be picked with a chamfer open, and only then.
    expect(has(box(opened([step("chamfer")], "s"), 13))).toEqual([13]);
  });

  it("makes a part whole that the pocket has by one of its levels", () => {
    const state = box(opened([step("pocket", [11], { levels: { "11": ["area@low"] } })], "s"), 11);
    expect(has(state)).toEqual([11]);
    expect(tieOf(state.project.steps[0])?.levels).toBeUndefined();
  });

  it("leaves out what is hidden or lost", () => {
    const state = box(opened([step("pocket", [12], {})], "s"), 4, 14);
    expect(has(state)).toEqual([12]);
    expect(said(state)).toBe("Left out: 1 shape lost from its part.");
  });

  it("does nothing to a step done by hand", () => {
    const glue = { ...step("pocket", [], undefined, "g"), task: { type: "glue", inlayId: "s" } } as Step;
    const state = opened([step("vcarve", [1]), glue], "g");
    expect(state.project.steps.map((one) => one.id)).toContain(state.activeStepId);
    expect(box(state, 1, 2)).toBe(state);
  });

  it("takes thousands of shapes at once, going through the drawing a few times and not once for each", () => {
    const many = Array.from({ length: 5000 }, (_, i) => drawn(i + 1, 0));
    const state = opened([step("pocket")], "s");
    const count = { reads: 0, most: 20 * 5000 };
    const big = { ...state, project: { ...state.project, design: design({ regions: counted(many, count), models: [] }) } };
    expect(has(box(big, ...many.map((r) => r.id)))).toHaveLength(5000);
    // The drawing's shapes are gone through a few times, and not once for each shape in the box.
    expect(count.reads).toBeGreaterThan(0);
    expect(count.reads).toBeLessThanOrEqual(count.most);
  });
});
