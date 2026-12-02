// The parts of 3D models are not of the drawing: what puts another drawing in its place leaves them where they lie.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, PlacedModel, Project } from "../core/types";
import { newProject, newStep, normaliseDesign, withModelsOf } from "./model";
import { initial as start, reducer, type Action, type AppState } from "./store";

const sq = (id: number, x: number) => ({ id, outer: [[x, 0], [x + 10, 0], [x + 10, 10], [x, 10]] as [number, number][], holes: [] });
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [40, 20, 6] };
const drawing = (extra: Partial<Design> = {}): Design => ({ sourceName: "old.svg", width: 100, height: 100, scale: 1, mirror: false, regions: [sq(1, 0)], ...extra });

function opened(design: Design | null): AppState {
  const blank = newProject("Bracket");
  const project: Project = { ...blank, design, steps: design ? [newStep("flat", [1], [], blank.setup)] : [] };
  return reducer(start, {
    type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
    project, projects: [{ id: project.id, name: project.name, modified: 1, folder: "", steps: project.steps.length }], folders: [], route: null,
  } as Action);
}

describe("a drawing put in place of another", () => {
  const incoming = drawing({ sourceName: "new.svg", width: 300, height: 200, regions: [sq(1, 50), sq(2, 80)] });

  it("leaves the parts of the 3D models where they lie, while the steps made from the old drawing go", () => {
    const state = reducer(opened(drawing({ models: [part] })), { type: "addDrawing", design: incoming, replace: true });
    expect(state.project.design?.models).toEqual([part]);
    expect(state.project.design?.sourceName).toBe("new.svg");
    expect([state.project.design?.width, state.project.design?.regions.length]).toEqual([300, 2]);
    expect(state.project.steps).toEqual([]);
  });

  it("has no list of models when there were none", () => {
    const state = reducer(opened(drawing()), { type: "addDrawing", design: incoming, replace: true });
    expect(state.project.design && "models" in state.project.design).toBe(false);
    expect(withModelsOf(incoming, null)).toBe(incoming);
    expect(withModelsOf(incoming, drawing({ models: [] }))).toBe(incoming);
  });

  it("keeps a part that was alone on its page when the first drawing is added beside it", () => {
    // A project with only a model has a page already: a drawing is added to it, and does not take its place.
    const alone = drawing({ sourceName: "bracket.step", width: 50, height: 30, regions: [], models: [part] });
    const state = reducer(opened(alone), { type: "addDrawing", design: incoming, replace: false });
    expect(state.project.design?.models).toEqual([part]);
    expect(state.project.design?.regions.length).toBe(2);
    // Taking the drawing back leaves the part.
    expect(reducer(state, { type: "undoDrawing" }).project.design?.models).toEqual([part]);
  });
});

describe("a drawing made anew from one with an old scale or mirror", () => {
  it("leaves the parts where they lie: their place is in the stock's millimetres, and the scale and mirror are of the shapes alone", () => {
    const old = drawing({ width: 50, height: 40, scale: 2, mirror: true, models: [part] });
    const made = normaliseDesign(old);
    expect([made.width, made.height, made.scale, made.mirror]).toEqual([100, 80, 1, false]);
    expect(made.models).toEqual([part]);
    // The shape, drawn from 0 to 10 on a page of 50 that is mirrored and doubled, lies from 80 to 100.
    expect(made.regions[0].outer.map(([x]) => x).sort((a, b) => a - b)).toEqual([80, 80, 100, 100]);
  });
});
