// Clicks on the pieces of a floor kept as pieces, through the app's reducer, with nothing open: click, click again, ctrl and shift.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, FlatArea, PlacedModel, Project, Ring } from "../core/types";
import { newProject } from "./model";
import { initial as start, reducer, type Action, type AppState } from "./store";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const bracket: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const FLOOR = "area@floor/p@60,60";
const NOTCH = "area@floor/p@30,40";
const NOTCH2 = "area@floor/p@30,80";
const OTHER = "area@other";
const AREAS: FlatArea[] = [
  { key: FLOOR, outer: square(40, 30, 100, 90), floor: 5, top: 12 },
  { key: NOTCH, outer: square(20, 40, 40, 50), floor: 5, top: 12 },
  { key: NOTCH2, outer: square(20, 70, 40, 80), floor: 5, top: 12 },
  { key: OTHER, outer: square(20, 30, 40, 40), floor: 9, top: 12 },
];
const outline: DesignRegion = { id: 1, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: AREAS } };
const design = (): Design => ({
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
  regions: [outline],
  models: [bracket],
});
function opened(): AppState {
  const project: Project = { ...newProject("Pieces"), design: design(), steps: [] };
  return reducer(start, { type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults, project, projects: [], folders: [], route: null } as Action);
}
const run = (state: AppState, ...actions: Action[]) => actions.reduce(reducer, state);
const picked = (state: AppState) => ({ ids: state.selection, levels: state.selectedLevels });
const click = (key: string, extra: { add?: boolean; take?: boolean } = {}): Action => ({ type: "clickLevel", shape: 1, key, ...extra });

describe("a click on a piece of a split floor", () => {
  it("picks the piece, and the click again picks every piece of the floor", () => {
    const once = run(opened(), click(NOTCH));
    expect(picked(once)).toEqual({ ids: [1], levels: { "1": [NOTCH] } });
    const twice = run(once, click(NOTCH));
    expect(twice.selection).toEqual([1]);
    expect(new Set(twice.selectedLevels["1"])).toEqual(new Set([FLOOR, NOTCH, NOTCH2]));
    expect(twice.selectedLevels["1"]).toHaveLength(3);
  });

  it("is a piece again on the next click, and ctrl and shift add and take one piece", () => {
    const floor = run(opened(), click(NOTCH), click(NOTCH));
    expect(picked(run(floor, click(NOTCH))).levels).toEqual({ "1": [NOTCH] });
    const without = run(floor, click(NOTCH2, { take: true }));
    expect(new Set(without.selectedLevels["1"])).toEqual(new Set([NOTCH, FLOOR]));
    const added = run(opened(), click(NOTCH), click(NOTCH2, { add: true }));
    expect(picked(added)).toEqual({ ids: [1], levels: { "1": [NOTCH, NOTCH2] } });
  });

  it("does not widen a level that is not split, however often it is clicked", () => {
    const state = run(opened(), click(OTHER), click(OTHER));
    expect(picked(state)).toEqual({ ids: [1], levels: { "1": [OTHER] } });
  });

  it("picks the whole part on a double click as before", () => {
    const whole = run(opened(), click(NOTCH), { type: "clickWholePart", shape: 1 });
    expect(picked(whole)).toEqual({ ids: [1], levels: {} });
  });
});
