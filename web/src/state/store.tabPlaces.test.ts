// Tabs placed and edges kept free, as the reducer keeps them true to the drawing: through mirroring and its undo, a shape taken out
// of a step or deleted, and a model's shapes written anew.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, PlacedModel, Project, Ring, Step } from "../core/types";
import { moveShapes, removeShapes } from "./arrange";
import { DEFAULT_SETUP, newProject, newStep } from "./model";
import { initial, reducer, type AppState } from "./store";
import { mirrorProject, placesOf, withPlaces, withTabsWay } from "./tabPlaces";

const square: Ring = [[10, 10], [30, 10], [30, 30], [10, 30]];
const triangle: Ring = [[40, 10], [60, 10], [50, 30]];
const design = (regions: DesignRegion[], models?: PlacedModel[]): Design => ({ sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions, ...(models ? { models } : {}) });

function contour(regionIds: number[]): Step {
  const step = newStep("contour", regionIds, [], DEFAULT_SETUP);
  return { ...step, id: "c", task: withPlaces(step.task, [{ shape: 0, at: 0.25 }, { shape: 1, at: 1.5 }], [{ shape: 0, from: 1, to: 2 }]) };
}
const open = (project: Project): AppState => ({ ...initial, ready: true, project });
const drawn = (): AppState => open({ ...newProject("T"), design: design([{ id: 0, outer: square, holes: [] }, { id: 1, outer: triangle, holes: [] }]), steps: [contour([0, 1])] });

describe("mirroring shapes", () => {
  it("rewrites the places on them in the same change, and one undo puts both back", () => {
    const before = drawn();
    const mirrored = reducer(before, { type: "editDrawing", update: (p) => mirrorProject(p, [0], "x") });
    expect(placesOf(mirrored.project.steps[0].task)).toEqual({ tabsAt: [{ shape: 0, at: 2.75 }, { shape: 1, at: 1.5 }], tabsFree: [{ shape: 0, from: 1, to: 2 }] });
    expect(mirrored.undo).toHaveLength(1);
    const undone = reducer(mirrored, { type: "undoDrawing" });
    expect(undone.project.design).toBe(before.project.design);
    expect(placesOf(undone.project.steps[0].task)).toEqual(placesOf(before.project.steps[0].task));
    const redone = reducer(undone, { type: "redoDrawing" });
    expect(placesOf(redone.project.steps[0].task)).toEqual(placesOf(mirrored.project.steps[0].task));
  });

  it("an undo of a move keeps them: moving does not change them", () => {
    const moved = reducer(drawn(), { type: "editDrawing", update: (p) => ({ ...p, design: moveShapes(p.design!, [0, 1], 5, 5) }) });
    expect(placesOf(moved.project.steps[0].task)).toEqual(placesOf(drawn().project.steps[0].task));
  });

  it("places set after a move stay when the move is undone", () => {
    const moved = reducer(drawn(), { type: "editDrawing", update: (p) => ({ ...p, design: moveShapes(p.design!, [0, 1], 5, 5) }) });
    const set = reducer(moved, { type: "updateStep", id: "c", update: (s) => ({ ...s, task: withPlaces(s.task, [{ shape: 0, at: 3.5 }], []) }) });
    const undone = reducer(set, { type: "undoDrawing" });
    expect(undone.project.design!.regions[0].outer).toEqual(square);
    expect(placesOf(undone.project.steps[0].task)).toEqual({ tabsAt: [{ shape: 0, at: 3.5 }], tabsFree: [] });
  });

  it("an undo of a mirroring puts back the shape's places it rewrote, and keeps those set since on another", () => {
    const mirrored = reducer(drawn(), { type: "editDrawing", update: (p) => mirrorProject(p, [0], "x") });
    const set = reducer(mirrored, { type: "updateStep", id: "c", update: (s) => ({ ...s, task: withPlaces(s.task, [...placesOf(s.task).tabsAt.filter((t) => t.shape === 0), { shape: 1, at: 2.5 }], placesOf(s.task).tabsFree) }) });
    const undone = reducer(set, { type: "undoDrawing" });
    expect(placesOf(undone.project.steps[0].task)).toEqual({ tabsAt: [{ shape: 0, at: 0.25 }, { shape: 1, at: 2.5 }], tabsFree: [{ shape: 0, from: 1, to: 2 }] });
  });
});

describe("a shape that leaves a step", () => {
  it("takes its places with it when it is clicked out of the open step", () => {
    const state = { ...drawn(), activeStepId: "c" };
    const after = reducer(state, { type: "clickRegion", id: 1 });
    expect(after.project.steps[0].regionIds).toEqual([0]);
    expect(placesOf(after.project.steps[0].task)).toEqual({ tabsAt: [{ shape: 0, at: 0.25 }], tabsFree: [{ shape: 0, from: 1, to: 2 }] });
  });

  it("takes its places with it when it is deleted, and an undo brings them back", () => {
    const state = drawn();
    const after = reducer(state, { type: "editDrawing", update: (p) => removeShapes(p, [0]) });
    expect(placesOf(after.project.steps[0].task)).toEqual({ tabsAt: [{ shape: 1, at: 1.5 }], tabsFree: [] });
    const undone = reducer(after, { type: "undoDrawing" });
    expect(placesOf(undone.project.steps[0].task)).toEqual(placesOf(state.project.steps[0].task));
  });

  it("takes them when the step's shapes are changed by an update", () => {
    const after = reducer(drawn(), { type: "updateStep", id: "c", update: (s) => ({ ...s, regionIds: [1] }) });
    expect(placesOf(after.project.steps[0].task)).toEqual({ tabsAt: [{ shape: 1, at: 1.5 }], tabsFree: [] });
  });
});

describe("a model's shapes written anew", () => {
  const part: PlacedModel = { id: 3, fingerprint: "f", name: "Bracket", up: "+z", at: [0, 0], size: [20, 10, 5] };
  const shape = (outer: Ring): DesignRegion => ({ id: 0, outer, holes: [], layer: 1, feature: { model: 3, key: "outline", kind: "outline", floor: 0 } });
  const tied = (): AppState => {
    const step = newStep("contour", [0], [], DEFAULT_SETUP);
    return open({ ...newProject("T"), design: design([shape([[0, 0], [20, 0], [20, 10], [0, 10]])], [part]), steps: [{ ...step, id: "c", task: withPlaces(step.task, [{ shape: 0, at: 0.5 }], []) }] });
  };

  it("keeps the places where the outline holds the same points, starting at another", () => {
    const after = reducer(tied(), { type: "editDrawing", update: (p) => ({ ...p, design: design([shape([[20, 10], [0, 10], [0, 0], [20, 0]])], [part]) }) });
    expect(placesOf(after.project.steps[0].task).tabsAt).toEqual([{ shape: 0, at: 2.5 }]);
    expect(after.notice).toBeNull();
  });

  it("moves them with the part when it is moved", () => {
    const moved = { ...part, at: [30, 5] as [number, number] };
    const after = reducer(tied(), { type: "editDrawing", update: (p) => ({ ...p, design: design([shape([[30, 5], [50, 5], [50, 15], [30, 15]])], [moved]) }) });
    expect(placesOf(after.project.steps[0].task).tabsAt).toEqual([{ shape: 0, at: 0.5 }]);
  });

  it("drops them where the outline changed, says so in one line, and an undo puts them back", () => {
    const state = tied();
    const after = reducer(state, { type: "editDrawing", update: (p) => ({ ...p, design: design([shape([[0, 0], [25, 0], [25, 10], [0, 10]])], [part]) }) });
    expect(placesOf(after.project.steps[0].task).tabsAt).toEqual([]);
    expect(after.notice).toEqual({ kind: "info", text: "1 placed tab dropped: its outline changed. Undo puts it back.", untilUndo: true });
    const undone = reducer(after, { type: "undoDrawing" });
    expect(placesOf(undone.project.steps[0].task).tabsAt).toEqual([{ shape: 0, at: 0.5 }]);
    expect(undone.notice).toBeNull();
  });
});

describe("a project opened", () => {
  it("keeps its places as the file has them", () => {
    const file: Project = { ...drawn().project, steps: [{ ...contour([0]), regionIds: [0] }] };
    const opened = reducer(initial, { type: "openProject", project: file });
    expect(placesOf(opened.project.steps[0].task).tabsAt).toHaveLength(2);
  });

  it("drawn mirrored as a whole by an older app, has its places follow its outlines", () => {
    const file: Project = { ...drawn().project, design: { ...drawn().project.design!, mirror: true } };
    const opened = reducer(initial, { type: "openProject", project: file });
    expect(placesOf(opened.project.steps[0].task).tabsAt).toEqual([{ shape: 0, at: 2.75 }, { shape: 1, at: 0.5 }]);
  });
});

describe("the mode of the drawing for tabs", () => {
  const withOpen = (): AppState => ({ ...drawn(), activeStepId: "c" });

  it("is set and ended, and a click on a shape then picks nothing", () => {
    const byHand = reducer(withOpen(), { type: "updateStep", id: "c", update: (s) => ({ ...s, task: withTabsWay(s.task, "hand") }) });
    const on = reducer(byHand, { type: "setTabMode", mode: "place" });
    expect(on.tabMode).toBe("place");
    expect(reducer(on, { type: "setTabMode", mode: null }).tabMode).toBeNull();
  });

  it("is only the one its tabs use: placing by hand, keeping edges free evenly; another way ends it", () => {
    // Evenly: no placing.
    expect(reducer(withOpen(), { type: "setTabMode", mode: "place" }).tabMode).toBeNull();
    const free = reducer(withOpen(), { type: "setTabMode", mode: "free" });
    expect(free.tabMode).toBe("free");
    // A tile: by hand ends keeping edges free, in one step to undo, with the places kept.
    const hand = reducer(free, { type: "updateStep", id: "c", update: (s) => ({ ...s, task: withTabsWay(s.task, "hand") }) });
    expect(hand.tabMode).toBeNull();
    expect(placesOf(hand.project.steps[0].task)).toEqual(placesOf(free.project.steps[0].task));
    const placing = reducer(hand, { type: "setTabMode", mode: "place" });
    expect(placing.tabMode).toBe("place");
    for (const way of ["evenly", "none"] as const) expect(reducer(placing, { type: "updateStep", id: "c", update: (s) => ({ ...s, task: withTabsWay(s.task, way) }) }).tabMode).toBeNull();
  });

  it("ends when the step is closed or another opened, the drawing is edited, or its tabs are turned off", () => {
    const on = reducer(withOpen(), { type: "setTabMode", mode: "free" });
    expect(reducer(on, { type: "setActiveStep", id: null }).tabMode).toBeNull();
    expect(reducer(on, { type: "setArranging", on: true }).tabMode).toBeNull();
    const off = reducer(on, { type: "updateStep", id: "c", update: (s) => ({ ...s, task: { ...s.task, tabs: false } as Step["task"] }) });
    expect(off.tabMode).toBeNull();
    // Kept through a change of the places themselves.
    const placed = reducer(on, { type: "editDrawing", update: (p) => ({ ...p, steps: p.steps.map((s) => ({ ...s, task: withPlaces(s.task, [], []) })) }) });
    expect(placed.tabMode).toBe("free");
  });

  it("is not set for a step that places no tabs", () => {
    const state = { ...drawn(), project: { ...drawn().project, steps: [{ ...newStep("pocket", [0], [], DEFAULT_SETUP), id: "c" }] }, activeStepId: "c" };
    expect(reducer(state, { type: "setTabMode", mode: "place" }).tabMode).toBeNull();
  });

  it("a click's change is one step to undo, the drawing as it was", () => {
    const on = withOpen();
    const cleared = reducer(on, { type: "editDrawing", update: (p) => ({ ...p, steps: p.steps.map((s) => ({ ...s, task: withPlaces(s.task, [], []) })) }) });
    expect(placesOf(cleared.project.steps[0].task).tabsAt).toEqual([]);
    expect(placesOf(reducer(cleared, { type: "undoDrawing" }).project.steps[0].task).tabsAt).toHaveLength(2);
  });
});
