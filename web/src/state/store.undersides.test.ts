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
