// Selecting parts in Edit: a part is selected as a whole, beside drawn shapes, and lets go where it is gone or hidden. Picking
// shapes for a step is as it was: there a part's shape is a shape.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, PlacedModel, Project, Ring } from "../core/types";
import { removeModel } from "../model/place";
import { changeLayer } from "./layers";
import { copySelection, moveSelection } from "./arrangeParts";
import { newProject, newStep } from "./model";
import { tieOf, withTie } from "../model/tie";
import { initial as start, reducer, type Action, type AppState } from "./store";

const FP = "a".repeat(64);
const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const partShape = (id: number, model: number, ring: Ring, layer: number): DesignRegion => ({ id, layer, outer: ring, holes: [], feature: { model, key: `k${id}`, kind: "area", floor: 2 } });
const bracket: PlacedModel = { id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [40, 20, 6] };
const plate: PlacedModel = { id: 2, fingerprint: FP, name: "plate.step", up: "+z", at: [100, 10], size: [30, 30, 4] };

/** A drawn square (1) and a drawn square (4), the bracket with its shapes (2, 3) on its locked layer, and the plate without shapes. */
function drawing(): Design {
  return {
    sourceName: "test.svg",
    width: 200,
    height: 100,
    scale: 1,
    mirror: false,
    layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
    regions: [{ id: 1, outer: square(0, 0, 10, 10), holes: [] }, partShape(2, 1, square(20, 30, 60, 50), 1), partShape(3, 1, square(25, 35, 30, 40), 1), { id: 4, outer: square(150, 50, 160, 60), holes: [] }],
    models: [bracket, plate],
  };
}

function opened(arranging = true): AppState {
  const project: Project = { ...newProject("Bracket"), design: drawing() };
  const loaded = reducer(start, {
    type: "loaded", tools: [], lists: {}, home: "browser", machine: start.machine, defaults: start.defaults,
    project, projects: [], folders: [], route: null,
  } as Action);
  return arranging ? reducer(loaded, { type: "setArranging", on: true }) : loaded;
}
const run = (state: AppState, ...actions: Action[]) => actions.reduce(reducer, state);
const picked = (state: AppState) => ({ shapes: state.selection, parts: state.selectedParts });

describe("a click while the drawing is edited", () => {
  it("on a part's shape selects the part as a whole, and none of its shapes", () => {
    expect(picked(run(opened(), { type: "clickRegion", id: 3 }))).toEqual({ shapes: [], parts: [1] });
  });

  it("on a part, its outline or its name, selects it alone; on a drawn shape, the shape alone", () => {
    const state = run(opened(), { type: "clickRegion", id: 1 }, { type: "clickPart", id: 2 });
    expect(picked(state)).toEqual({ shapes: [], parts: [2] });
    expect(picked(run(state, { type: "clickRegion", id: 4 }))).toEqual({ shapes: [4], parts: [] });
  });

  it("with Shift adds a part to shapes and parts, and takes it away again", () => {
    const state = run(opened(), { type: "clickRegion", id: 1 }, { type: "clickRegion", id: 2, add: true }, { type: "clickPart", id: 2, add: true });
    expect(picked(state)).toEqual({ shapes: [1], parts: [1, 2] });
    expect(picked(run(state, { type: "clickRegion", id: 3, add: true }))).toEqual({ shapes: [1], parts: [2] });
    expect(picked(run(state, { type: "clickRegion", id: 4, add: true }))).toEqual({ shapes: [1, 4], parts: [1, 2] });
  });

  it("does not pick a part on a hidden layer, nor one that is not in the drawing", () => {
    const hidden = run(opened(), { type: "editDrawing", update: (p) => ({ ...p, design: changeLayer(p.design!, 1, { hidden: true }) }) });
    expect(run(hidden, { type: "clickPart", id: 1 })).toBe(hidden);
    expect(run(opened(), { type: "clickPart", id: 9 }).selectedParts).toEqual([]);
  });
});

describe("a click while shapes are picked", () => {
  it("picks one of a part's shapes, as it did, and never a part", () => {
    const state = opened(false);
    expect(picked(run(state, { type: "clickRegion", id: 3 }))).toEqual({ shapes: [3], parts: [] });
    expect(run(state, { type: "clickPart", id: 1 })).toBe(state);
    expect(picked(run(state, { type: "setSelection", ids: [2, 3], parts: [1] }))).toEqual({ shapes: [2, 3], parts: [] });
  });
});

describe("setting the selection while the drawing is edited", () => {
  it("takes a part for its shapes, with the parts named, and leaves out what is gone", () => {
    expect(picked(run(opened(), { type: "setSelection", ids: [1, 2, 3, 4], parts: [2, 9] }))).toEqual({ shapes: [1, 4], parts: [2, 1] });
  });

  it("without parts named, selects no part but those of the shapes", () => {
    const state = run(opened(), { type: "clickPart", id: 2 });
    expect(picked(run(state, { type: "setSelection", ids: [] }))).toEqual({ shapes: [], parts: [] });
    expect(picked(run(state, { type: "setSelection", ids: [1] }))).toEqual({ shapes: [1], parts: [] });
  });
});

describe("the parts selected", () => {
  const withParts = () => run(opened(), { type: "clickRegion", id: 1 }, { type: "clickPart", id: 1, add: true }, { type: "clickPart", id: 2, add: true });

  it("are let go of where the selection is: leaving Edit, a drawing tool, opening a step or a project", () => {
    expect(run(withParts(), { type: "setArranging", on: false }).selectedParts).toEqual([]);
    expect(run(withParts(), { type: "setArranging", on: true }).selectedParts).toEqual([]);
    expect(run(withParts(), { type: "setDrawTool", tool: "rectangle" }).selectedParts).toEqual([]);
    expect(run(withParts(), { type: "setDrawTool", tool: null }).selectedParts).toEqual([1, 2]);
    expect(run(withParts(), { type: "setActiveStep", id: null }).selectedParts).toEqual([]);
    expect(run(withParts(), { type: "openProject", project: { ...newProject("Other"), design: drawing() } }).selectedParts).toEqual([]);
  });

  it("stay through a change of the drawing, but for a part taken away or hidden", () => {
    const state = withParts();
    const moved = run(state, { type: "editDrawing", update: (p) => ({ ...p, design: moveSelection(p.design!, [1], [1, 2], 5, 5) }) });
    expect(picked(moved)).toEqual({ shapes: [1], parts: [1, 2] });
    expect(run(moved, { type: "editDrawing", update: (p) => removeModel(p, 1) }).selectedParts).toEqual([2]);
    expect(run(moved, { type: "editDrawing", update: (p) => ({ ...p, design: changeLayer(p.design!, 1, { hidden: true }) }) }).selectedParts).toEqual([2]);
  });

  it("are what a change names, when it names a selection", () => {
    const state = withParts();
    const edit = (extra: Partial<Extract<Action, { type: "editDrawing" }>>) => run(state, { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, width: 300 } }), ...extra });
    expect(picked(edit({ select: [4] }))).toEqual({ shapes: [4], parts: [] });
    expect(picked(edit({ selectParts: [2] }))).toEqual({ shapes: [], parts: [2] });
    expect(picked(edit({ select: [1], selectParts: [1, 9] }))).toEqual({ shapes: [1], parts: [1] });
  });

  it("move with their shapes as one step, which undo takes back and redo makes again, keeping them selected", () => {
    const state = withParts();
    const moved = run(state, { type: "editDrawing", update: (p) => ({ ...p, design: moveSelection(p.design!, state.selection, state.selectedParts, 10, 0) }) });
    expect(moved.undo.length).toBe(state.undo.length + 1);
    expect(moved.project.design!.models![0].at).toEqual([30, 30]);
    expect(moved.project.design!.regions.find((r) => r.id === 2)!.outer[0]).toEqual([30, 30]);
    const back = run(moved, { type: "undoDrawing" });
    expect(back.project.design!.models![0].at).toEqual([20, 30]);
    expect(back.project.design!.regions.find((r) => r.id === 1)!.outer[0]).toEqual([0, 0]);
    expect(picked(back)).toEqual({ shapes: [1], parts: [1, 2] });
    expect(run(back, { type: "redoDrawing" }).project.design!.models![0].at).toEqual([30, 30]);
  });

  it("let go on undo and redo of a part that is not in the drawing there", () => {
    const state = run(opened(), { type: "editDrawing", update: (p) => removeModel(p, 1) });
    const back = run(state, { type: "undoDrawing" }, { type: "clickPart", id: 1 }, { type: "clickPart", id: 2, add: true });
    expect(back.selectedParts).toEqual([1, 2]);
    expect(run(back, { type: "redoDrawing" }).selectedParts).toEqual([2]);
  });

  it("are folded with the shapes into one step of nudges", () => {
    const state = withParts();
    const nudge = (at: number): Action => ({ type: "editDrawing", tag: "nudge", at, update: (p) => ({ ...p, design: moveSelection(p.design!, [1], [1, 2], 1, 0) }) });
    const nudged = run(state, nudge(1000), nudge(1100), nudge(1200));
    expect(nudged.undo.length).toBe(state.undo.length + 1);
    expect(nudged.project.design!.models!.map((m) => m.at[0])).toEqual([23, 103]);
  });
});

describe("nudges of one selection and then another", () => {
  const nudge = (at: number): Action => ({ type: "editDrawing", tag: "nudge", at, update: (p) => ({ ...p, design: moveSelection(p.design!, [], [1], 1, 0) }) });

  it("are two steps to undo: another selection between them ends the run", () => {
    const state = run(opened(), { type: "clickPart", id: 1 });
    const a = run(state, nudge(1000), nudge(1100));
    expect(a.undo.length).toBe(state.undo.length + 1);
    // Another part, then nudges of it within the second.
    const b = run(a, { type: "clickPart", id: 2 }, nudge(1200), nudge(1300));
    expect(b.undo.length).toBe(state.undo.length + 2);
    const c = run(a, { type: "clickRegion", id: 4 }, nudge(1200));
    expect(c.undo.length).toBe(state.undo.length + 2);
    const d = run(a, { type: "setSelection", ids: [1] }, nudge(1200));
    expect(d.undo.length).toBe(state.undo.length + 2);
  });

  it("are one run while the selection is clicked to what it is", () => {
    const state = run(opened(), { type: "clickPart", id: 1 });
    const a = run(state, nudge(1000), { type: "clickPart", id: 1 }, nudge(1100));
    expect(a.undo.length).toBe(state.undo.length + 1);
  });
});

describe("a copy of a part and a drawn shape", () => {
  it("is one step to undo, with the copies selected after, and undo takes it all back", () => {
    const state = run(opened(), { type: "clickRegion", id: 1 }, { type: "clickPart", id: 1, add: true });
    const copy = copySelection(state.project.design!, state.selection, state.selectedParts);
    const copied = run(state, { type: "editDrawing", update: (p) => ({ ...p, design: copy.design }), select: copy.shapes, selectParts: copy.parts });
    expect(copied.undo.length).toBe(state.undo.length + 1);
    expect(picked(copied)).toEqual({ shapes: copy.shapes, parts: [3] });
    expect(copied.project.design!.models!.map((m) => m.id)).toEqual([1, 2, 3]);
    const back = run(copied, { type: "undoDrawing" });
    expect(back.project.design).toEqual(state.project.design);
    // What was copied is gone, and is let go of.
    expect(picked(back)).toEqual({ shapes: [], parts: [] });
  });
});

describe("nudges with something else between them", () => {
  const nudge = (at: number): Action => ({ type: "editDrawing", tag: "nudge", at, update: (p) => ({ ...p, design: moveSelection(p.design!, [], [1], 1, 0) }) });

  it("are two steps around a write of the core, which is a step of its own", () => {
    const state = run(opened(), { type: "clickPart", id: 1 });
    const written: Action = { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, models: p.design!.models!.map((m) => (m.id === 1 ? { ...m, at: [m.at[0], m.at[1] + 1] as [number, number] } : m)) } }) };
    const after = run(state, nudge(1000), written, nudge(1100));
    expect(after.undo.length).toBe(state.undo.length + 3);
  });

  it("are two steps around an undo", () => {
    const state = run(opened(), { type: "clickPart", id: 1 });
    const after = run(state, nudge(1000), nudge(1100), { type: "undoDrawing" }, nudge(1200));
    expect(after.undo.length).toBe(state.undo.length + 1);
    expect(after.redo.length).toBe(0);
    expect(after.project.design!.models![0].at).toEqual([21, 30]);
  });
});

describe("a notice of the last change of the drawing", () => {
  const moved: Action = { type: "editDrawing", update: (p) => ({ ...p, design: moveSelection(p.design!, [1], [], 1, 0) }) };

  it("goes when that change is undone; another notice stays", () => {
    const said = run(opened(), moved, { type: "notice", notice: { kind: "info", text: '"test-part.step": 1 shape a step uses is lost. Undo turns it back.', untilUndo: true } });
    expect(run(said, { type: "undoDrawing" }).notice).toBeNull();
    const other = run(opened(), moved, { type: "notice", notice: { kind: "info", text: "Something else." } });
    expect(run(other, { type: "undoDrawing" }).notice?.text).toBe("Something else.");
    // Redo does not take it away either: there is nothing then of the change to be wrong.
    expect(run(said, { type: "redoDrawing" }).notice?.untilUndo).toBe(true);
  });
});

describe("a part's plain edge", () => {
  /** The drawing with a plain edge (5) rimming the bracket's shape 3, and the step of `type` open on `held`, tied to the part. */
  function withPlain(type: "chamfer" | "drill" | null, held: number[] = []): AppState {
    const state = opened(false);
    const design = state.project.design!;
    const plain: DesignRegion = { id: 5, layer: 1, outer: square(25, 35, 30, 40), holes: [], feature: { model: 1, key: "plain@5", kind: "edge", floor: 6, top: 6, edge: { side: "inside", width: 0 } } };
    const steps = type ? [withTie(newStep(type, held, [], state.project.setup), {})] : [];
    return { ...state, project: { ...state.project, design: { ...design, regions: [...design.regions, plain] }, steps }, activeStepId: steps[0]?.id ?? null };
  }

  it("is in no selection but while a chamfer is open", () => {
    expect(run(withPlain(null), { type: "setSelection", ids: [3, 5] }).selection).toEqual([3]);
    expect(run(withPlain("drill"), { type: "setSelection", ids: [3, 5] }).selection).toEqual([3]);
    expect(run(withPlain("chamfer"), { type: "setSelection", ids: [3, 5] }).selection).toEqual([3, 5]);
  });

  it("is taken by a click with a chamfer open, and by none with a drilling open", () => {
    expect(run(withPlain("chamfer"), { type: "clickRegion", id: 5 }).project.steps[0].regionIds).toEqual([5]);
    const drilling = withPlain("drill");
    expect(run(drilling, { type: "clickRegion", id: 5 })).toBe(drilling);
    const none = withPlain(null);
    expect(run(none, { type: "clickRegion", id: 5 })).toBe(none);
  });

  it("held by a step that does not show it, as an old file may have it, is taken out by a click", () => {
    expect(run(withPlain("drill", [5]), { type: "clickRegion", id: 5 }).project.steps[0].regionIds).toEqual([]);
  });

  it("typed as wide as the chamfer's own width, when that width changes to it, is no width typed", () => {
    const state = withPlain("chamfer", [5]);
    const id = state.project.steps[0].id;
    const typed = run(state, { type: "updateStep", id, update: (j) => withTie({ ...j, task: { ...j.task, width: 1 } as typeof j.task }, { widths: { "5": 2 } }) });
    expect(tieOf(typed.project.steps[0])?.widths).toEqual({ "5": 2 });
    const same = run(typed, { type: "updateStep", id, update: (j) => ({ ...j, task: { ...j.task, width: 2 } as typeof j.task }) });
    expect(tieOf(same.project.steps[0])).toEqual({});
  });

  it("while the drawing is edited, selects its part as a whole", () => {
    const state = run(withPlain(null), { type: "setArranging", on: true });
    expect(picked(run(state, { type: "setSelection", ids: [5] }))).toEqual({ shapes: [], parts: [1] });
  });
});
