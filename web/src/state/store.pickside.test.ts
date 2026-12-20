// Which shapes a click takes once a turn brings a part's underside up: those of the face up where the step stands, or the switch's.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { StepSide } from "../core/types";
import { bottomShapes, pocket, project as probe, topShapes, turn } from "../model/testParts";
import { sidesCache } from "./sidesCache";
import { sidesKey } from "./turn";
import { pickSide } from "./pickSide";
import { initial as start, reducer, type Action, type AppState } from "./store";

const side = (stepId: string, n: number, face: "top" | "bottom"): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: face === "top" ? [[1, 0, 0], [0, 1, 0], [0, 0, 1]] : [[-1, 0, 0], [0, 1, 0], [0, 0, -1]] });
// Ids 0 to 2 are of the face first up, 3 to 5 of the underside.
async function opened(open: string | null): Promise<AppState> {
  const project = probe([pocket("a", []), turn(), pocket("b", [])], [...topShapes(), ...bottomShapes()]);
  sidesCache.ask(project.id, sidesKey(project.steps), async () => [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom")]);
  await Promise.resolve();
  const state = reducer(start, {
    type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
    project, projects: [{ id: project.id, name: project.name, modified: 1, folder: "", steps: project.steps.length }], folders: [], route: null,
  } as Action);
  return reducer(state, { type: "setActiveStep", id: open });
}
const held = (state: AppState, id: string) => state.project.steps.find((s) => s.id === id)!.regionIds;

describe("a click on a part's shape", () => {
  it("takes a shape of the underside for a step of side 2, and none of the face first up", async () => {
    let state = await opened("b");
    state = reducer(state, { type: "clickRegion", id: 4 });
    expect(held(state, "b")).toEqual([4]);
    state = reducer(state, { type: "clickRegion", id: 1 });
    expect(held(state, "b")).toEqual([4]);
  });

  it("takes a shape of the face first up for a step of side 1, and none of the underside", async () => {
    let state = await opened("a");
    state = reducer(state, { type: "clickRegion", id: 4 });
    expect(held(state, "a")).toEqual([]);
    state = reducer(state, { type: "clickRegion", id: 1 });
    expect(held(state, "a")).toEqual([1]);
  });

  it("lets a step that waits give a shape back", async () => {
    let state = await opened("a");
    state = reducer(state, { type: "updateStep", id: "a", update: (s) => ({ ...s, regionIds: [4] }) });
    expect(held(reducer(state, { type: "clickRegion", id: 4 }), "a")).toEqual([]);
  });

  it("picks for the side the switch is on while no step is open, and is selected there", async () => {
    let state = await opened(null);
    pickSide.set(state.project.id, 2);
    state = reducer(state, { type: "setSelection", ids: [1, 4] });
    expect(state.selection).toEqual([4]);
    pickSide.set(state.project.id, null);
    state = reducer(state, { type: "setSelection", ids: [1, 4] });
    expect(state.selection).toEqual([1]);
  });
});
