// Picking a part's levels through the app's reducer: into the selection with nothing open, into a Pocket that is open, a new step
// made of the levels selected, what is pointed at from a card, and the levels a step holds kept to its shapes through a deleted
// part and its undo. And what a double click on a row of the layers does.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, FlatArea, PlacedModel, Project, Ring, Step } from "../core/types";
import { LEVELS_FOR_POCKETS } from "../model/levels";
import { faceAction } from "../model/pickFace";
import { layerRowActions } from "../model/partCard";
import { removeModel } from "../model/place";
import { tieOf } from "../model/tie";
import { changeLayer } from "./layers";
import { newProject, newStep, newStepOn } from "./model";
import { initial as start, reducer, type Action, type AppState } from "./store";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const bracket: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const AREAS: FlatArea[] = [
  { key: "area@high", outer: square(20, 30, 60, 60), floor: 9 },
  { key: "area@low", outer: square(60, 30, 100, 90), floor: 5, top: 9 },
];
const outline: DesignRegion = { id: 1, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: AREAS } };
const hole: DesignRegion = { id: 2, layer: 1, outer: square(40, 70, 45, 75), holes: [], feature: { model: 1, key: "area@hole", kind: "area", floor: 0, top: 12 } };
const drawn: DesignRegion = { id: 3, layer: 0, outer: square(150, 10, 190, 40), holes: [] };
const design = (): Design => ({
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
  regions: [drawn, outline, hole],
  models: [bracket],
});

function opened(steps: Step[] = [], active: string | null = null): AppState {
  const project: Project = { ...newProject("Levels"), design: design(), steps };
  const loaded = reducer(start, {
    type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
    project, projects: [], folders: [], route: null,
  } as Action);
  return active ? reducer(loaded, { type: "setActiveStep", id: active }) : loaded;
}
const run = (state: AppState, ...actions: Action[]) => actions.reduce(reducer, state);
const picked = (state: AppState) => ({ ids: state.selection, levels: state.selectedLevels });
const level = (key: string, extra: { add?: boolean; take?: boolean } = {}): Action => ({ type: "clickLevel", shape: 1, key, ...extra });
const step = (type: "pocket" | "contour", regionIds: number[] = [], fromModel?: object): Step => {
  const blank = newStep(type, regionIds, [], newProject("x").setup);
  return { ...blank, id: "s", task: { ...blank.task, ...(fromModel ? { fromModel } : {}) } } as Step;
};
const levelsOf = (state: AppState) => tieOf(state.project.steps[0])?.levels;

describe("a level clicked with nothing open", () => {
  it("makes the selection that level; Shift adds, Ctrl takes away", () => {
    let state = run(opened(), { type: "clickRegion", id: 3 }, level("area@low"));
    expect(picked(state)).toEqual({ ids: [1], levels: { "1": ["area@low"] } });
    state = run(state, { type: "clickRegion", id: 3 }, level("area@low", { take: true }));
    expect(picked(state)).toEqual({ ids: [3], levels: {} });
    state = run(state, level("area@high", { add: true }));
    expect(picked(state)).toEqual({ ids: [3, 1], levels: { "1": ["area@high"] } });
  });

  it("picked one by one until all are is the part whole; the last taken away takes the outline", () => {
    const whole = run(opened(), level("area@low"), level("area@high", { add: true }));
    expect(picked(whole)).toEqual({ ids: [1], levels: {} });
    // Shift on a level of a part picked whole changes nothing; Ctrl takes that level alone.
    expect(picked(run(whole, level("area@low", { add: true })))).toEqual({ ids: [1], levels: {} });
    const one = run(whole, level("area@low", { take: true }));
    expect(picked(one)).toEqual({ ids: [1], levels: { "1": ["area@high"] } });
    expect(picked(run(one, level("area@high", { take: true })))).toEqual({ ids: [], levels: {} });
  });

  it("is let go when the selection is cleared, or the outline is clicked out of it", () => {
    const one = run(opened(), level("area@low"));
    expect(picked(run(one, { type: "setSelection", ids: [] }))).toEqual({ ids: [], levels: {} });
    expect(picked(run(one, { type: "clickRegion", id: 1 }))).toEqual({ ids: [], levels: {} });
    // Selecting the outline as a shape selects it whole.
    expect(picked(run(one, { type: "setSelection", ids: [1] }))).toEqual({ ids: [1], levels: {} });
  });

  it("takes the part whole by its outline's line, or by a double click", () => {
    const one = run(opened(), level("area@low"));
    expect(picked(run(one, { type: "clickWholePart", shape: 1 }))).toEqual({ ids: [1], levels: {} });
    expect(picked(run(opened(), { type: "clickWholePart", shape: 1, sure: true }, { type: "clickWholePart", shape: 1, sure: true }))).toEqual({ ids: [1], levels: {} });
  });

  it("does nothing while the drawing is edited, for a key the outline has not, or on a hidden layer", () => {
    expect(picked(run(opened(), { type: "setArranging", on: true }, level("area@low")))).toEqual({ ids: [], levels: {} });
    expect(picked(run(opened(), level("area@none")))).toEqual({ ids: [], levels: {} });
    const hidden = run(opened(), { type: "editDrawing", update: (p) => ({ ...p, design: changeLayer(p.design!, 1, { hidden: true }) }) }, level("area@low"));
    expect(picked(hidden)).toEqual({ ids: [], levels: {} });
  });

  it("makes a pocket of the levels selected, and any other step of the part whole", () => {
    const state = run(opened(), level("area@low"));
    const pocket = newStepOn("pocket", state.selection, state.project.design!, [], state.defaults, 18, state.selectedLevels);
    if (!("step" in pocket)) throw new Error(pocket.refused);
    expect(pocket.step.regionIds).toEqual([1]);
    expect(tieOf(pocket.step)?.levels).toEqual({ "1": ["area@low"] });
    const contour = newStepOn("contour", state.selection, state.project.design!, [], state.defaults, 18, state.selectedLevels);
    if (!("step" in contour)) throw new Error(contour.refused);
    expect(tieOf(contour.step)?.levels).toBeUndefined();
  });
});

describe("a level clicked with a step open", () => {
  it("goes into a Pocket and comes out of it, its levels written", () => {
    let state = run(opened([step("pocket")], "s"), level("area@low"));
    expect(state.project.steps[0].regionIds).toEqual([1]);
    expect(levelsOf(state)).toEqual({ "1": ["area@low"] });
    state = run(state, level("area@high", { add: true }));
    expect(levelsOf(state)).toBeUndefined();
    state = run(state, level("area@high", { take: true }));
    expect(levelsOf(state)).toEqual({ "1": ["area@low"] });
    state = run(state, level("area@low"));
    expect(state.project.steps[0].regionIds).toEqual([]);
    // The selection is left as it was.
    expect(picked(state)).toEqual({ ids: [], levels: {} });
  });

  it("does nothing to any other step, and says why", () => {
    const before = opened([step("contour")], "s");
    const state = run(before, level("area@low"));
    expect(state.project.steps).toBe(before.project.steps);
    expect(state.notice?.text).toBe(LEVELS_FOR_POCKETS);
  });

  it("leaves the step with no levels of an outline clicked out of it", () => {
    const state = run(opened([step("pocket", [1, 2], { levels: { "1": ["area@low"] } })], "s"), { type: "clickRegion", id: 1 });
    expect(state.project.steps[0].regionIds).toEqual([2]);
    expect(levelsOf(state)).toBeUndefined();
  });
});

describe("a step's levels when its part goes", () => {
  it("go with the part, and come back with it on undo", () => {
    const before = opened([step("pocket", [1, 2], { levels: { "1": ["area@low"] } }), { ...step("pocket", [3]), id: "t" }]);
    const gone = run(before, { type: "editDrawing", update: (p) => removeModel(p, 1) });
    expect(gone.project.steps.map((j) => j.id)).toEqual(["t"]);
    const back = run(gone, { type: "undoDrawing" });
    expect(back.project.steps[0].regionIds).toEqual([1, 2]);
    expect(levelsOf(back)).toEqual({ "1": ["area@low"] });
  });

  it("go back with the step's shapes on undo", () => {
    // A change to the drawing, then the outline taken out of the step: Undo gives the step its shapes, and its levels with them.
    const before = opened([step("pocket", [1], { levels: { "1": ["area@low"] } })]);
    const moved = run(before, { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, regions: p.design!.regions.filter((r) => r.id !== 3) } }) });
    const changed = run(moved, { type: "updateStep", id: "s", update: (j) => ({ ...j, regionIds: [] }) });
    expect(levelsOf(changed)).toBeUndefined();
    expect(levelsOf(run(changed, { type: "undoDrawing" }))).toEqual({ "1": ["area@low"] });
  });
});

describe("a click on a part's outer wall in the 3D view", () => {
  /** The click on the outer wall, as the view makes it, run through the reducer. */
  const wall = (state: AppState, keys: { add?: boolean; take?: boolean } = {}): AppState => {
    const action = faceAction({ aim: { target: { shape: 1 } }, onPart: true, add: !!keys.add, take: !!keys.take, picked: false, stepOpen: state.activeStepId !== null, outline: 1 });
    return action ? reducer(state, action as Action) : state;
  };

  it("takes a part picked in part whole, as the outline's line does in the drawing; Ctrl takes it out", () => {
    const one = run(opened(), level("area@low"));
    expect(picked(wall(one))).toEqual({ ids: [1], levels: {} });
    expect(picked(wall(one, { add: true }))).toEqual({ ids: [1], levels: {} });
    expect(picked(wall(one, { take: true }))).toEqual({ ids: [], levels: {} });
    // The same as the line.
    expect(picked(wall(one))).toEqual(picked(run(one, { type: "clickWholePart", shape: 1 })));
  });

  it("with a Pocket open on some of its levels, makes it all of them, never taking the outline out", () => {
    const state = wall(opened([step("pocket", [1], { levels: { "1": ["area@low"] } })], "s"));
    expect(state.project.steps[0].regionIds).toEqual([1]);
    expect(levelsOf(state)).toBeUndefined();
    const shift = wall(opened([step("pocket", [1], { levels: { "1": ["area@low"] } })], "s"), { add: true });
    expect(shift.project.steps[0].regionIds).toEqual([1]);
    expect(levelsOf(shift)).toBeUndefined();
  });

  it("twice and then a double click ends with the part whole, with and without a step open", () => {
    const twice = (state: AppState) => reducer(wall(wall(state)), { type: "clickWholePart", shape: 1, sure: true });
    expect(picked(twice(opened()))).toEqual({ ids: [1], levels: {} });
    expect(picked(twice(run(opened(), level("area@low"))))).toEqual({ ids: [1], levels: {} });
    const open = twice(opened([step("pocket", [1], { levels: { "1": ["area@low"] } })], "s"));
    expect(open.project.steps[0].regionIds).toEqual([1]);
    expect(levelsOf(open)).toBeUndefined();
    // On a level: click, click, then the double click.
    const onLevel = run(opened([step("pocket")], "s"), level("area@low"), level("area@low"), { type: "clickWholePart", shape: 1, sure: true });
    expect(onLevel.project.steps[0].regionIds).toEqual([1]);
    expect(levelsOf(onLevel)).toBeUndefined();
  });
});

describe("a step's levels when the part's levels change", () => {
  it("stay as picked when a level not picked goes, and the picked are all there are: the part is not taken whole", () => {
    const three = [...AREAS, { key: "area@deep", outer: square(70, 40, 80, 50), floor: 2, top: 5 }];
    const withAreas = (areas: FlatArea[]) => (p: Project): Project => ({
      ...p,
      design: { ...p.design!, regions: p.design!.regions.map((r) => (r.id === 1 ? { ...r, feature: { ...r.feature!, areas } } : r)) },
    });
    const before = run(opened([step("pocket", [1], { levels: { "1": ["area@high", "area@low"] } })]), { type: "editDrawing", update: withAreas(three) });
    expect(levelsOf(before)).toEqual({ "1": ["area@high", "area@low"] });
    const after = run(before, { type: "editDrawing", update: withAreas(AREAS) });
    expect(levelsOf(after)).toEqual({ "1": ["area@high", "area@low"] });
    // A level picked that went stays too, lost, until it is taken out.
    const lost = run(opened([step("pocket", [1], { levels: { "1": ["area@low", "area@gone"] } })]), { type: "editDrawing", update: withAreas(AREAS) });
    expect(levelsOf(lost)).toEqual({ "1": ["area@low", "area@gone"] });
  });
});

describe("what is pointed at from outside the drawing", () => {
  it("is held, changes no project and no undo, and is let go", () => {
    const before = opened();
    const state = run(before, { type: "hoverTarget", target: { shape: 1, key: "area@low" } });
    expect(state.hovered).toEqual({ shape: 1, key: "area@low" });
    expect(state.project).toBe(before.project);
    expect(state.undo).toBe(before.undo);
    expect(run(state, { type: "hoverTarget", target: { shape: 1, key: "area@low" } })).toBe(state);
    expect(run(state, { type: "hoverTarget", target: null }).hovered).toBeNull();
  });
});

describe("a double click on a row of the layers", () => {
  const now = (arranging: boolean, activeStepId: string | null = null) => ({ arranging, activeStepId });

  it("on a part's row selects the part whole: its outline while shapes are picked, the part alone while the drawing is edited", () => {
    expect(layerRowActions(design(), 1, now(false))).toEqual([{ type: "setSelection", ids: [1] }]);
    expect(layerRowActions(design(), 1, now(true))).toEqual([{ type: "clickPart", id: 1, add: undefined }]);
    const state = run(opened(), level("area@low"), ...layerRowActions(design(), 1, now(false)));
    expect(picked(state)).toEqual({ ids: [1], levels: {} });
  });

  it("on a row of drawn shapes selects them all, as its count does, in either mode", () => {
    expect(layerRowActions(design(), 0, now(false))).toEqual([{ type: "setSelection", ids: [3] }]);
    expect(layerRowActions(design(), 0, now(true))).toEqual([{ type: "setSelection", ids: [3] }]);
  });

  it("does nothing with a step open, on a hidden layer, or a locked one while the drawing is edited", () => {
    expect(layerRowActions(design(), 0, now(false, "s"))).toEqual([]);
    expect(layerRowActions(changeLayer(design(), 0, { hidden: true }), 0, now(false))).toEqual([]);
    expect(layerRowActions(changeLayer(design(), 0, { locked: true }), 0, now(true))).toEqual([]);
    expect(layerRowActions(changeLayer(design(), 0, { locked: true }), 0, now(false))).toEqual([{ type: "setSelection", ids: [3] }]);
  });
});
