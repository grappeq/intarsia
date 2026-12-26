// A step that turns the bar names its part: no click and no box in the drawing puts a shape in it.
import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Ring } from "../core/types";
import { boxIntoStep } from "../model/boxPick";
import { newProject, newStep } from "./model";
import { initial, reducer, type Action } from "./store";

const square: Ring = [[0, 0], [10, 0], [10, 10], [0, 10]];
const design: Design = { sourceName: "", width: 20, height: 20, scale: 1, mirror: false, regions: [{ id: 1, outer: square, holes: [] }] };

describe("a box over shapes with a turning step open", () => {
  it.each(["lathe", "part_off"] as const)("adds none to a %s", (type) => {
    const step = newStep(type, [], [], newProject().setup);
    expect(boxIntoStep(step, design, [1], new Map(), "top")).toEqual({ step, left: null });
  });
});

describe("a click on a shape with a turning step open", () => {
  it.each(["lathe", "part_off"] as const)("adds none to a %s", (type) => {
    const step = newStep(type, [], [], newProject().setup);
    const project = { ...newProject("Bar"), design, steps: [step] };
    const loaded = reducer(initial, { type: "loaded", tools: [], lists: {}, home: "browser", machine: initial.machine, defaults: initial.defaults, project, projects: [], folders: [], route: null } as Action);
    const open = reducer(loaded, { type: "setActiveStep", id: step.id });
    expect(reducer(open, { type: "clickRegion", id: 1 }).project.steps[0].regionIds).toEqual([]);
  });
});
