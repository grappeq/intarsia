// A part's shapes are written from its model and never changed by hand: what
// arranges, layers and replaces the drawing leaves them alone, and undo and
// redo take them back and forth with the part.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Feature, FoundShape, PlacedModel, Project, Ring } from "../core/types";
import { bringModel, type Bringing } from "../model/bring";
import { shapesOf, withFeatures } from "../model/features";
import { movedBy, removeModel, withModel } from "../model/place";
import { addLine, addShape, duplicateShapes, emptiedSteps, keepOnly, mirrorShapes, moveShapes, moveToLayer, removeShapes, rotateShapes, scaleShapes, stretchShapes, trimBoard } from "./arrange";
import { activeLayerOf, addLayer, changeLayer, removeLayer, reorderLayers } from "./layers";
import { addDrawing, newProject, newStep, withModelsOf } from "./model";
import { initial, reducer, type Action, type AppState } from "./store";

const FP = "a".repeat(64);
const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const hole = (x0: number, y0: number, x1: number, y1: number): Ring => [...square(x0, y0, x1, y1)].reverse();
const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12], ...extra });
const feature = (key: string, extra: Partial<Feature> = {}): Feature => ({ model: 1, key, kind: "area", floor: 7, ...extra });

/** The part's shapes as the core finds them: the top area, open, with the pocket as an island-free area inside it; the pocket; and a way through inside the pocket. Areas inside areas, as a part has them. */
const found = (): FoundShape[] => [
  { outer: square(14, 24, 106, 96), holes: [], feature: feature("area@top", { floor: 12, open: 6 }) },
  { outer: square(40, 40, 60, 60), holes: [hole(45, 45, 55, 55)], feature: feature("area@pocket", { top: 12 }) },
  { outer: square(45, 45, 55, 55), holes: [], feature: feature("area@way", { floor: 0, top: 7 }) },
];

/** A drawn plate (0) beside the part, and the part's shapes (1, 2, 3) on its layer (1). */
function drawing(): Design {
  const design: Design = { sourceName: "plate.svg", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: square(120, 10, 190, 60), holes: [] }], models: [part()] };
  return withFeatures(design, 1, found(), []);
}
const theirs = (design: Design) => shapesOf(design, 1);

describe("what arranges the drawing, and a part's shapes", () => {
  it("does not move, turn, scale, stretch or mirror them", () => {
    const design = drawing();
    for (const change of [
      (d: Design) => moveShapes(d, [0, 1, 2], 5, 5),
      (d: Design) => rotateShapes(d, [0, 2], 30),
      (d: Design) => scaleShapes(d, [2, 3], 2, "left"),
      (d: Design) => stretchShapes(d, [1], 2, 1, [0, 0]),
      (d: Design) => mirrorShapes(d, [0, 3], "x"),
    ]) {
      const after = change(design);
      expect(theirs(after)).toEqual(theirs(design));
    }
    expect(moveShapes(design, [1, 2, 3], 5, 5)).toBe(design);
    expect(moveShapes(design, [0, 2], 5, 0).regions[0].outer[0]).toEqual([125, 10]);
  });

  it("does not delete them, nor take them out of steps, nor count a step emptied by them", () => {
    const project = { ...newProject("p"), design: drawing() } as Project;
    const step = newStep("pocket", [2, 0], [], project.setup);
    const withStep = { ...project, steps: [step] };
    expect(removeShapes(withStep, [1, 2, 3])).toBe(withStep);
    const after = removeShapes(withStep, [0, 2]);
    expect(after.design!.regions.map((r) => r.id)).toEqual([1, 2, 3]);
    expect(after.steps[0].regionIds).toEqual([2]);
    expect(emptiedSteps(withStep, [2])).toEqual([]);
  });

  it("copies none of them: a copy is drawn, without a feature", () => {
    const design = drawing();
    expect(duplicateShapes(design, [2], 5)).toEqual({ design, ids: [] });
    const copied = duplicateShapes(design, [0, 2], 5);
    expect(copied.ids).toEqual([4]);
    expect(copied.design.regions.find((r) => r.id === 4)?.feature).toBeUndefined();
  });

  it("keeps them with their part when every other shape is deleted, and fits the stock to the part's box, not to its open areas", () => {
    const project = { ...newProject("p"), design: drawing() } as Project;
    const kept = keepOnly(project, [0], 5);
    expect(theirs(kept.design!).map((r) => r.id)).toEqual([1, 2, 3]);
    // The plate from 120 to 190 and 10 to 60, the part from 20 to 100 and 30 to 90: 5 mm round both, the open area's 6 mm not counted.
    expect([kept.design!.width, kept.design!.height]).toEqual([180, 90]);
    const fitted = trimBoard(drawing(), 5);
    // The left of the part and the bottom of the plate come to 5 mm from the stock's edges.
    expect(fitted.models![0].at).toEqual([5, 25]);
    // What lies on the page moves with it: the part's shapes with the part.
    expect(theirs(fitted)[1].outer[0]).toEqual([25, 35]);
  });

  it("puts no drawn shape on a part's layer, and none of a part's shapes on another", () => {
    const design = drawing();
    expect(moveToLayer(design, [0], 1)).toBe(design);
    expect(moveToLayer(design, [2, 3], 0)).toBe(design);
  });

  it("nests nothing on a part's layer, and cuts no hole of a drawn shape into a part's area or of a part's area into a drawn one", () => {
    const design = drawing();
    // A drawn shape over the pocket, on the drawing's layer, and one round the whole part.
    const over = addShape(design, square(42, 42, 58, 58), 0).design;
    expect(theirs(over)).toEqual(theirs(design));
    const round = addShape(design, square(0, 0, 110, 110), 0).design;
    expect(round.regions.find((r) => r.id === 4)?.holes).toEqual([]);
    // Moving a drawn shape into the part's areas, and out again, leaves them as they were.
    const into = moveShapes(over, [4], 1, 1);
    expect(theirs(into)).toEqual(theirs(design));
    // The way through lies in the pocket's hole on the same layer, and is no child of it: moving drawn shapes about does not close that hole.
    expect(theirs(removeShapes({ ...newProject("p"), design: into } as Project, [4]).design!)).toEqual(theirs(design));
  });
});

describe("a part's layer", () => {
  it("is never drawn on", () => {
    const design = drawing();
    expect(activeLayerOf(design, 1).id).toBe(0);
    expect(activeLayerOf({ ...design, layers: [design.layers![1], { ...design.layers![0], locked: true }] }, null).id).toBe(0);
  });

  it("keeps its name, its part and its lock, and may be hidden and coloured", () => {
    const design = drawing();
    expect(changeLayer(design, 1, { locked: false, name: "Mine", model: 7 })).toBe(design);
    expect(changeLayer(design, 1, { hidden: true, color: "#0f8a7a" }).layers![1]).toEqual({ id: 1, name: "bracket.step", locked: true, model: 1, hidden: true, color: "#0f8a7a" });
    // No layer of drawn shapes becomes a part's.
    expect(changeLayer(design, 0, { model: 1 }).layers![0].model).toBeUndefined();
  });

  it("is not deleted but with its part, and the last layer of drawn shapes stays", () => {
    const project = { ...newProject("p"), design: drawing() } as Project;
    expect(removeLayer(project, 1)).toBe(project);
    expect(removeLayer(project, 0)).toBe(project);
  });
});

describe("a drawing replaced or added to, and a part's shapes", () => {
  it("keeps the parts with their shapes and layers when the drawing is replaced, under the new one's layers, with ids above its own", () => {
    const incoming: Design = { sourceName: "new.svg", width: 300, height: 200, scale: 1, mirror: false, regions: [0, 1, 2, 3, 4].map((id) => ({ id, outer: square(id * 10, 0, id * 10 + 5, 5), holes: [] })) };
    const replaced = withModelsOf(incoming, drawing());
    expect(replaced.models).toEqual([part()]);
    expect(replaced.layers).toEqual([
      { id: 0, name: "Layer 1" },
      { id: 1, name: "bracket.step", locked: true, model: 1 },
    ]);
    expect(theirs(replaced).map((r) => [r.id, r.layer, r.feature?.key])).toEqual([
      [5, 1, "area@top"],
      [6, 1, "area@pocket"],
      [7, 1, "area@way"],
    ]);
  });

  it("takes nothing of a model's from a drawing brought in: what it brings is drawn", () => {
    const forged: Design = { sourceName: "x.svg", width: 10, height: 10, scale: 1, mirror: false, regions: [{ id: 0, layer: 3, outer: square(0, 0, 5, 5), holes: [], feature: feature("area@x") }], layers: [{ id: 3, name: "Forged", model: 1, locked: true }] };
    const added = addDrawing(drawing(), forged);
    expect(added.design.regions.find((r) => r.id === added.ids[0])?.feature).toBeUndefined();
    expect(added.design.layers?.some((l) => l.name === "Forged" && l.model !== undefined)).toBe(false);
    const replaced = withModelsOf(forged, null);
    expect(replaced.regions[0].feature).toBeUndefined();
    expect(replaced.layers?.[0].model).toBeUndefined();
  });
});

describe("more of what leaves a part's shapes alone", () => {
  it("keeps the steps on a part's shapes when every other shape is deleted", () => {
    const project = { ...newProject("p"), design: drawing() } as Project;
    const onPart = newStep("pocket", [2], [], project.setup);
    const onPlate = newStep("contour", [0], [onPart], project.setup);
    const kept = keepOnly({ ...project, design: addShape(project.design!, square(150, 100, 160, 110), 0).design, steps: [onPart, onPlate] }, [0], 5);
    expect(kept.steps.map((s) => s.regionIds)).toEqual([[2], [0]]);
  });

  it("deletes a layer of drawn shapes while a part's layer is there, and never the part's", () => {
    const two = addLayer(drawing()).design;
    const project = { ...newProject("p"), design: two } as Project;
    const top = two.layers![0].id;
    const after = removeLayer(project, top);
    expect(after.design!.layers!.map((l) => l.name)).toEqual(["Layer 1", "bracket.step"]);
    expect(theirs(after.design!)).toEqual(theirs(two));
    expect(removeLayer(after, 1)).toBe(after);
  });

  it("puts a part's layer in another place among the layers, and nothing else of it changes", () => {
    const design = drawing();
    const moved = reorderLayers(design, 1, 0);
    expect(moved.layers).toEqual([design.layers![1], design.layers![0]]);
    expect(moved.regions).toBe(design.regions);
  });

  it("keeps a part's layer hidden and coloured when the drawing is replaced", () => {
    const before = changeLayer(drawing(), 1, { hidden: true, color: "#8a3fc4" });
    const incoming: Design = { sourceName: "new.svg", width: 300, height: 200, scale: 1, mirror: false, regions: [{ id: 0, outer: square(0, 0, 5, 5), holes: [] }] };
    expect(withModelsOf(incoming, before).layers![1]).toEqual({ id: 1, name: "bracket.step", locked: true, model: 1, hidden: true, color: "#8a3fc4" });
  });

  it("draws nothing on a part's layer, also when asked to", () => {
    const design = drawing();
    expect(addShape(design, square(0, 0, 5, 5), 1)).toEqual({ design, id: -1 });
    expect(addLine(design, [[0, 0], [5, 5]], 1)).toEqual({ design, id: -1 });
  });
});

describe("a model's shape whose part is no longer in the drawing", () => {
  // As a file may hold it: the part is gone, its shapes and layer are left.
  const orphaned = (): Design => ({ ...drawing(), models: undefined });

  it("is taken as drawn: moved, deleted, and its layer unlocked, renamed and deleted like any other", () => {
    const design = orphaned();
    expect(moveShapes(design, [2], 5, 0).regions.find((r) => r.id === 2)!.outer[0]).toEqual([45, 40]);
    const project = { ...newProject("p"), design } as Project;
    expect(removeShapes(project, [2]).design!.regions.map((r) => r.id)).toEqual([0, 1, 3]);
    expect(changeLayer(design, 1, { locked: false, name: "Old part" }).layers![1]).toMatchObject({ name: "Old part" });
    expect(changeLayer(design, 1, { locked: false }).layers![1].locked).toBeUndefined();
    expect(removeLayer(project, 1).design!.regions.map((r) => r.id)).toEqual([0]);
    expect(activeLayerOf({ ...design, layers: [{ ...design.layers![1], locked: false }, design.layers![0]] }, 1).id).toBe(1);
  });
});

describe("undo and redo of a part with its shapes", () => {
  /** The app's state with a project open, and a host that changes it as the page would. */
  function opened(design: Design | null) {
    const project = { ...newProject("Bracket"), design };
    let state: AppState = reducer(initial, {
      type: "loaded",
      tools: [],
      lists: {},
      home: "browser",
      machine: initial.machine,
      defaults: initial.defaults,
      project,
      projects: [],
      folders: [],
      route: null,
    } as Action);
    const apply = (action: Action) => (state = reducer(state, action));
    return { now: () => state, apply };
  }
  const shapeIds = (state: AppState) => state.project.design!.regions.filter((r) => r.feature).map((r) => r.id);

  it("takes the shapes back and forth with placing, moving and removing the part, and the step that holds one with them", async () => {
    const plate: Design = { sourceName: "plate.svg", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: square(120, 10, 190, 60), holes: [] }] };
    const app = opened(plate);
    // Placed, with its shapes, as one step.
    const to: Bringing = {
      fingerprintOf: async () => FP,
      read: async () => ({ triangles: new Float32Array(9), size: [80, 60, 12], bodies: 1, kinds: {} }),
      has: async () => true,
      keep: async () => undefined,
      project: () => app.now().project,
      change: async (update) => app.apply({ type: "editDrawing", update }).project,
      checks: async () => [],
      features: async (_part, placed) => found().map((shape) => ({ ...shape, feature: { ...shape.feature, model: placed.id } })),
    };
    await bringModel({ name: "bracket.step", bytes: new Uint8Array([97]) }, to);
    expect(app.now().undo.length).toBe(1);
    expect(shapeIds(app.now())).toEqual([1, 2, 3]);
    const placed = app.now().project;

    // A step on the pocket and the plate.
    const step = newStep("pocket", [2, 0], [], placed.setup);
    app.apply({ type: "updateProject", update: (p) => ({ ...p, steps: [step] }) });

    // Moved: carried, one step.
    app.apply({ type: "editDrawing", update: (p) => ({ ...p, design: withModel(p.design!, 1, (m) => movedBy(m, 10, 0)) }) });
    const moved = app.now().project;
    expect(moved.design!.regions.find((r) => r.id === 2)!.outer[0][0]).toBe(placed.design!.regions.find((r) => r.id === 2)!.outer[0][0] + 10);

    // Removed: shapes, layer and the step's shape go together, one step.
    app.apply({ type: "editDrawing", update: (p) => removeModel(p, 1) });
    expect(shapeIds(app.now())).toEqual([]);
    expect(app.now().project.design!.layers).toBeUndefined();
    expect(app.now().project.steps[0].regionIds).toEqual([0]);

    // Undo: the part comes back where it was moved to, with its shapes and the step's shape; nothing is worked out.
    app.apply({ type: "undoDrawing" });
    expect(app.now().project.design).toBe(moved.design);
    expect(app.now().project.steps[0].regionIds).toEqual([2, 0]);
    app.apply({ type: "undoDrawing" });
    expect(app.now().project.design).toBe(placed.design);
    app.apply({ type: "undoDrawing" });
    expect(app.now().project.design!.models).toBeUndefined();
    expect(shapeIds(app.now())).toEqual([]);
    // The step on the pocket was made after the part was placed: with the pocket not there, it goes, as a step made since does.
    expect(app.now().project.steps).toEqual([]);

    // Redo, all the way: placed, with the step back; moved; removed.
    app.apply({ type: "redoDrawing" });
    expect(app.now().project.design).toBe(placed.design);
    expect(app.now().project.steps.map((s) => s.regionIds)).toEqual([[2, 0]]);
    app.apply({ type: "redoDrawing" });
    expect(app.now().project.design).toBe(moved.design);
    app.apply({ type: "redoDrawing" });
    expect(shapeIds(app.now())).toEqual([]);
    expect(app.now().project.steps[0].regionIds).toEqual([0]);
  });
});
