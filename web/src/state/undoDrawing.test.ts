// Undoing an edit of the drawing must not undo what was done to the list of steps meanwhile: the order the steps
// are cut in stays as it was put.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Project } from "../core/types";
import { newProject, newStep } from "./model";
import { initial as start, reducer, type Action, type AppState } from "./store";

const sq = (id: number, x: number) => ({ id, outer: [[x, 0], [x + 10, 0], [x + 10, 10], [x, 10]], holes: [] });

function opened(): { state: AppState; ids: string[] } {
  const blank = newProject("Coaster");
  const design = { width: 100, height: 100, regions: [sq(1, 0), sq(2, 20), sq(3, 40)] } as unknown as Project["design"];
  const a = newStep("flat", [1], [], blank.setup);
  const b = newStep("flat", [2], [a], blank.setup);
  const c = newStep("flat", [3], [a, b], blank.setup);
  const project = { ...blank, design, steps: [a, b, c] };
  const state = reducer(start, {
    type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
    project, projects: [{ id: project.id, name: project.name, modified: 1, folder: "", steps: 3 }], folders: [], route: null,
  } as Action);
  return { state, ids: [a.id, b.id, c.id] };
}

const nudge = (p: Project): Project => ({
  ...p,
  design: { ...p.design!, regions: p.design!.regions.map((r) => (r.id === 3 ? { ...r, outer: r.outer.map(([x, y]) => [x + 1, y]) } : r)) } as Project["design"],
});
const order = (s: AppState) => s.project.steps.map((x) => x.id);

describe("undo of a drawing edit after the steps were reordered", () => {
  it("keeps the order the steps were put in since", () => {
    const { state, ids } = opened();
    let s = reducer(state, { type: "editDrawing", update: nudge });
    s = reducer(s, { type: "updateProject", update: (p) => ({ ...p, steps: [p.steps[2], p.steps[0], p.steps[1]] }) });
    expect(order(s)).toEqual([ids[2], ids[0], ids[1]]);
    s = reducer(s, { type: "undoDrawing" });
    expect(order(s)).toEqual([ids[2], ids[0], ids[1]]);
    s = reducer(s, { type: "redoDrawing" });
    expect(order(s)).toEqual([ids[2], ids[0], ids[1]]);
  });

  it("keeps a step made in the middle of the list where it was put", () => {
    const { state, ids } = opened();
    let s = reducer(state, { type: "editDrawing", update: nudge });
    const extra = { ...s.project.steps[0], id: "extra", regionIds: [1] };
    s = reducer(s, { type: "updateProject", update: (p) => ({ ...p, steps: [p.steps[0], extra, p.steps[1], p.steps[2]] }) });
    s = reducer(s, { type: "undoDrawing" });
    expect(order(s)).toEqual([ids[0], "extra", ids[1], ids[2]]);
  });

  it("brings back the steps a deleted shape took along where they stood", () => {
    const { state, ids } = opened();
    let s = reducer(state, {
      type: "editDrawing",
      update: (p) => ({ ...p, design: { ...p.design!, regions: p.design!.regions.filter((r) => r.id !== 2) } as Project["design"], steps: p.steps.filter((x) => x.id !== ids[1]) }),
    });
    expect(order(s)).toEqual([ids[0], ids[2]]);
    s = reducer(s, { type: "undoDrawing" });
    expect(order(s)).toEqual([ids[0], ids[1], ids[2]]);
  });
});
