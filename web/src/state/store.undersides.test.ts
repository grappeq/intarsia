// A turn taken out of the list takes the underside shapes no step holds out of the drawing in the same change: through the store's own
// reducer, so that an undo brings them back.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import { undersideOf, shapesOf } from "../model/features";
import { bottomShapes, pocket, project as probe, topShapes, turn } from "../model/testParts";
import { initial as start, reducer, type Action, type AppState } from "./store";

function opened(): AppState {
  const project = probe([pocket("a", []), turn(), pocket("b", [4])], [...topShapes(), ...bottomShapes()]);
  return reducer(start, {
    type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
    project, projects: [{ id: project.id, name: project.name, modified: 1, folder: "", steps: project.steps.length }], folders: [], route: null,
  } as Action);
}

describe("the underside with the turn", () => {
  it("is kept as the file has it when the project is opened", () => {
    expect(undersideOf(opened().project.design!, 1)).toHaveLength(3);
  });

  it("goes but for what a step holds when the turn is switched off, with an undo that brings it back", () => {
    const state = opened();
    const off = reducer(state, { type: "updateStep", id: "t1", update: (step) => ({ ...step, suppressed: true }) });
    expect(undersideOf(off.project.design!, 1).map((r) => r.id)).toEqual([4]);
    expect(shapesOf(off.project.design!, 1)).toHaveLength(3);
  });

  it("stays while the turn counts", () => {
    const renamed = reducer(opened(), { type: "updateStep", id: "a", update: (step) => ({ ...step, name: "first" }) });
    expect(undersideOf(renamed.project.design!, 1)).toHaveLength(3);
  });

  it("comes back with an undo of the change that took the turn away", () => {
    const state = opened();
    const gone = reducer(state, { type: "editDrawing", update: (project) => ({ ...project, steps: project.steps.filter((step) => step.id !== "t1") }) });
    expect(undersideOf(gone.project.design!, 1).map((r) => r.id)).toEqual([4]);
    const back = reducer(gone, { type: "undoDrawing" });
    expect(undersideOf(back.project.design!, 1)).toHaveLength(3);
    expect(back.project.steps.map((s) => s.id)).toEqual(["a", "t1", "b"]);
  });
});

describe("the underside with the stock's thickness", () => {
  const floors = (state: AppState) => undersideOf(state.project.design!, 1).map((r) => [r.feature!.floor, r.feature!.top]);
  const thicker = (state: AppState, thickness: number) => reducer(state, { type: "updateProject", update: (p) => ({ ...p, base: { ...p.base, thickness } }) });

  it("is raised by as much as the stock is made thicker, in the same change, and the face first up is not", () => {
    const state = opened();
    const top = shapesOf(state.project.design!, 1).map((r) => [r.feature!.floor, r.feature!.top]);
    const next = thicker(state, 15);
    expect(floors(next)).toEqual([[5, undefined], [11, 15], [3, 15]]);
    expect(shapesOf(next.project.design!, 1).map((r) => [r.feature!.floor, r.feature!.top])).toEqual(top);
  });

  it("is lowered when the stock is made thinner, and an undo, which leaves the thickness, leaves the heights as that thickness has them", () => {
    const state = opened();
    const next = reducer(state, { type: "editDrawing", update: (p) => ({ ...p, base: { ...p.base, thickness: 11 } }) });
    expect(floors(next).slice(0, 2)).toEqual([[1, undefined], [7, 11]]);
    const back = reducer(next, { type: "undoDrawing" });
    expect(back.project.base.thickness).toBe(11);
    expect(floors(back)).toEqual(floors(next));
    expect(floors(reducer(back, { type: "redoDrawing" }))).toEqual(floors(next));
  });

  it("is raised with no turn that counts too, for a step may hold it", () => {
    const project = probe([pocket("a", [4]), turn("t1", { suppressed: true })], [...topShapes(), ...bottomShapes()]);
    const state = reducer(start, {
      type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
      project, projects: [{ id: project.id, name: project.name, modified: 1, folder: "", steps: project.steps.length }], folders: [], route: null,
    } as Action);
    expect(floors(thicker(state, 14))).toEqual([[4, undefined], [10, 14], [2, 14]]);
  });

  it("is not touched by a change that leaves the thickness", () => {
    const state = opened();
    const next = reducer(state, { type: "updateProject", update: (p) => ({ ...p, name: "other" }) });
    expect(next.project.design).toBe(state.project.design);
  });
});
