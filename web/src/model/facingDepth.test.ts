// The depth a Facing is filled in with from the part under it: what it is, when there is none, how it follows the shapes of a facing
// made in the app, and that a depth somebody typed is left alone.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, FacingOp, PlacedModel, Project, Ring, Step } from "../core/types";
import { runCommand } from "../agent/commands";
import type { Host } from "../agent/host";
import { newProject, newStepOn } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { facingDepthToPart, withDepthFollowing, withDepthToPart } from "./facingDepth";
import { lowPartHint } from "./rapid";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const part = (id: number, at: [number, number], height: number, extra: Partial<PlacedModel> = {}): PlacedModel => ({ id, fingerprint: "a".repeat(64), name: `${id}.step`, up: "+z", at, size: [40, 30, height], ...extra });
const outline = (id: number, model: number, x: number, y: number): DesignRegion => ({ id, layer: model, outer: square(x, y, x + 40, y + 30), holes: [], feature: { model, key: "outline@0", kind: "outline", floor: 0 } });

/** In stock 18 mm thick: part 1, 15 high, part 2, 10 high, each with its outline (11, 12); a drawn shape over part 2 (3) and one over none (4). */
const design = (models: PlacedModel[] = [part(1, [10, 10], 15), part(2, [100, 10], 10)]): Design => ({
  sourceName: "", width: 200, height: 150, scale: 1, mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "1.step", model: 1 }, { id: 2, name: "2.step", model: 2 }],
  regions: [outline(11, 1, 10, 10), outline(12, 2, 100, 10), { id: 3, layer: 0, outer: square(110, 15, 120, 25), holes: [] }, { id: 4, layer: 0, outer: square(10, 100, 30, 120), holes: [] }],
  models,
});
const facing = (regionIds: number[], task: Partial<FacingOp> = {}): Step =>
  ({ id: "f", name: "Facing 1", material: "hardwood", regionIds, task: { type: "facing", above: 0, depth: 0.5, margin: 0, pattern: "raster", toolId: null, ...task } }) as Step;
const depthOf = (step: Step) => (step.task as FacingOp).depth;

describe("the depth from the stock's top to the part under a facing", () => {
  it("is that of the part whose shapes it has, and of a part under a drawn shape", () => {
    expect(facingDepthToPart(facing([11]), design(), 18)).toBe(3);
    expect(facingDepthToPart(facing([12]), design(), 18)).toBe(8);
    expect(facingDepthToPart(facing([3]), design(), 18)).toBe(8);
  });

  it("is that of the highest part, over several and over the whole stock, so that none is cut into", () => {
    expect(facingDepthToPart(facing([11, 12]), design(), 18)).toBe(3);
    expect(facingDepthToPart(facing([]), design(), 18)).toBe(3);
    // The area is the box round the shapes: from a shape above part 1 to part 2 it takes part 1 in.
    expect(facingDepthToPart(facing([4, 12]), design(), 18)).toBe(3);
  });

  it("counts a part the margin reaches, not one the area only touches", () => {
    expect(facingDepthToPart(facing([12], { margin: 49 }), design(), 18)).toBe(8);
    expect(facingDepthToPart(facing([12], { margin: 50 }), design(), 18)).toBe(8);
    expect(facingDepthToPart(facing([12], { margin: 51 }), design(), 18)).toBe(3);
  });

  it("takes the shapes as they lie on the stock, the drawing scaled and mirrored, as the core does", () => {
    const shape: DesignRegion = { id: 5, layer: 0, outer: square(10, 10, 20, 20), holes: [] };
    const under = (x: number, y: number, how: Partial<Design>) => facingDepthToPart(facing([5]), { ...design([part(1, [x, y], 15, { size: [4, 4, 15] })]), regions: [shape], ...how }, 18);
    expect(under(30, 30, { scale: 2 })).toBe(3);
    expect(under(12, 12, { scale: 2 })).toBeNull();
    // 200 wide: mirrored, it lies from 180 to 190.
    expect(under(184, 12, { mirror: true })).toBe(3);
    expect(under(12, 12, { mirror: true })).toBeNull();
    expect(under(370, 30, { mirror: true, scale: 2 })).toBe(3);
  });

  it("counts how far a part is lifted, and how it is turned", () => {
    expect(facingDepthToPart(facing([11]), design([part(1, [10, 10], 15, { lift: 1.2 })]), 18)).toBe(1.8);
    // Shape 4 begins at y 100: a part 40 by 30 at y 65 ends short of it, at 95, and turned a quarter reaches under it, to 105.
    expect(facingDepthToPart(facing([4]), design([part(1, [0, 65], 15)]), 18)).toBeNull();
    expect(facingDepthToPart(facing([4]), design([part(1, [0, 65], 15, { turn: 90 })]), 18)).toBe(3);
  });

  it("is to the thousandth, without the last bits of binary arithmetic", () => {
    expect(facingDepthToPart(facing([]), design([part(1, [10, 10], 14.7)]), 18)).toBe(3.3);
    expect(facingDepthToPart(facing([]), design([part(1, [10, 10], 44 / 3)]), 18)).toBe(3.333);
  });

  it("is none without a part under it, or with one that reaches the stock's top", () => {
    expect(facingDepthToPart(facing([4]), design(), 18)).toBeNull();
    expect(facingDepthToPart(facing([]), design([]), 18)).toBeNull();
    expect(facingDepthToPart(facing([]), null, 18)).toBeNull();
    expect(facingDepthToPart(facing([99]), design(), 18)).toBeNull();
    expect(facingDepthToPart(facing([11]), design(), 15)).toBeNull();
    expect(facingDepthToPart(facing([11]), design(), 12)).toBeNull();
    expect(facingDepthToPart(facing([11]), design(), 15.0000001)).toBeNull();
  });

  it("is none for a facing that trims what stands above the surface, or starts below it, nor for another step", () => {
    expect(facingDepthToPart(facing([11], { above: 4 }), design(), 18)).toBeNull();
    expect(facingDepthToPart(facing([11], { aboveAuto: true }), design(), 18)).toBeNull();
    expect(facingDepthToPart(facing([11], { startDepth: 1 }), design(), 18)).toBeNull();
    const pocket = { ...facing([11]), task: { type: "pocket", depth: 3, pattern: "offset", clearingToolIds: [] } } as Step;
    expect(facingDepthToPart(pocket, design(), 18)).toBeNull();
    expect(withDepthToPart(pocket, design(), 18)).toBe(pocket);
  });
});

describe("a facing given other shapes", () => {
  it("follows them while it has the depth it was filled in with, and keeps one typed", () => {
    const follow = (was: Step, ids: number[]) => depthOf(withDepthFollowing(was, { ...was, regionIds: ids }, design(), 18, 0.5));
    expect(follow(facing([], { depth: 3 }), [12])).toBe(8);
    expect(follow(facing([12], { depth: 8 }), [12, 11])).toBe(3);
    expect(follow(facing([12], { depth: 8 }), [4])).toBe(0.5);
    expect(follow(facing([4]), [11])).toBe(3);
    expect(follow(facing([], { depth: 4 }), [12])).toBe(4);
    expect(follow(facing([4], { above: 4 }), [11])).toBe(0.5);
  });
});

describe("a facing given another margin, or made one that trims", () => {
  const change = (was: Step, task: Partial<FacingOp>) => depthOf(withDepthFollowing(was, { ...was, task: { ...was.task, ...task } as FacingOp }, design(), 18, 0.5));

  it("goes no deeper than the parts the margin reaches, and keeps a depth typed", () => {
    expect(change(facing([12], { depth: 8 }), { margin: 60 })).toBe(3);
    expect(change(facing([12], { depth: 3, margin: 60 }), { margin: 0 })).toBe(8);
    expect(change(facing([12], { depth: 7 }), { margin: 60 })).toBe(7);
  });

  it("is left alone as it starts or stops trimming", () => {
    expect(change(facing([12], { depth: 8 }), { aboveAuto: true })).toBe(8);
    expect(change(facing([12], { aboveAuto: true }), { aboveAuto: undefined })).toBe(0.5);
  });
});

describe("a facing made in the app", () => {
  const opened = (step: Step): AppState => {
    const project: Project = { ...newProject("Facing"), design: design(), steps: [step] };
    return { ...initial, ready: true, project, activeStepId: step.id };
  };

  it("has the part's depth from the start, and the usual one where no part says", () => {
    const made = (ids: number[], d = design()) => {
      const chosen = newStepOn("facing", ids, d, [], newProject("x").setup, 18);
      return "step" in chosen ? depthOf(chosen.step) : chosen.refused;
    };
    expect(made([11])).toBe(3);
    expect(made([])).toBe(3);
    expect(made([4])).toBe(0.5);
    expect(made([], design([]))).toBe(0.5);
  });

  it("follows the shapes clicked, also the part clicked whole, until a depth is typed", () => {
    const at = (state: AppState) => depthOf(state.project.steps[0]);
    let state = opened(facing([], { depth: 3 }));
    state = reducer(state, { type: "clickRegion", id: 12 });
    expect(at(state)).toBe(8);
    state = reducer(state, { type: "clickWholePart", shape: 11, how: "toggle" } as unknown as Action);
    expect(at(state)).toBe(3);
    state = reducer(state, { type: "updateStep", id: "f", update: (j) => ({ ...j, task: { ...j.task, depth: 2 } as FacingOp }) });
    state = reducer(state, { type: "clickRegion", id: 11 });
    expect(state.project.steps[0].regionIds).toEqual([12]);
    expect(at(state)).toBe(2);
  });
});

describe("a facing added by an agent", () => {
  function app(): Host {
    let state: AppState = { ...initial, ready: true, project: { ...initial.project, base: { ...initial.project.base, thickness: 18 }, design: design(), steps: [] } };
    return { state: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  }
  const added = async (input: Record<string, unknown>) => {
    const host = app();
    await runCommand("step_add", { type: "facing", ...input }, host);
    return depthOf(host.state().project.steps[0]);
  };

  it("goes down to the part unless a depth is given, with the margin given counted", async () => {
    expect(await added({ shapeIds: [12] })).toBe(8);
    expect(await added({})).toBe(3);
    expect(await added({ shapeIds: [12], task: { margin: 60 } })).toBe(3);
    expect(await added({ shapeIds: [12], task: { depth: 1 } })).toBe(1);
    expect(await added({ shapeIds: [12], task: { above: 2 } })).toBe(0.5);
  });
});

describe("a facing changed by an agent", () => {
  it("follows its shapes and margin as on the page, but for a depth given, then or before", async () => {
    let state: AppState = { ...initial, ready: true, project: { ...initial.project, base: { ...initial.project.base, thickness: 18 }, design: design(), steps: [facing([4])] } };
    const host: Host = { state: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
    const after = async (input: Record<string, unknown>) => {
      await runCommand("step_update", { id: "f", ...input }, host);
      return depthOf(state.project.steps[0]);
    };
    expect(await after({ shapeIds: [12] })).toBe(8);
    expect(await after({ task: { margin: 60 } })).toBe(3);
    expect(await after({ name: "Top" })).toBe(3);
    expect(await after({ shapeIds: [4], task: { margin: 0, depth: 1 } })).toBe(1);
    expect(await after({ shapeIds: [11] })).toBe(1);
  });
});

describe("what is said of a part lower than the stock", () => {
  it("is let go by a facing with the depth filled in, where the part's top is no whole thousandth", () => {
    const d = design([part(1, [10, 10], 44 / 3)]);
    const contour = { id: "c", name: "c", material: "hardwood", regionIds: [11], task: { type: "contour", side: "outside", depth: null, tabs: true, toolId: null, fromModel: {} } } as Step;
    const base = { thickness: 18, material: "hardwood" };
    expect(lowPartHint({ design: d, base, steps: [contour] }, "c")).toContain("add a Facing");
    expect(lowPartHint({ design: d, base, steps: [withDepthToPart(facing([11]), d, 18), contour] }, "c")).toBeNull();
  });
});
