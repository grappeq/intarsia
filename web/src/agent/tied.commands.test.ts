// An agent's commands for steps tied to the model, run against the app's own
// reducer, with a core that answers what a step cuts and nothing else.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({
  core: {
    call: (method: string, _project: unknown, stepId: string) => {
      if (method !== "stepCuts") return Promise.reject(new Error("no core in a test"));
      if (stepId === "broken") return Promise.reject(new Error('operation "Pocket 1": depth must be greater than 0'));
      if (stepId === "refused") return Promise.resolve({ refused: ["1 of its shapes is not in the model's new file (shape 14): take it out, or choose another."] });
      return Promise.resolve({
        cuts: [
          { shape: 11, start: 6, depth: 11, through: false, side: "inside" },
          { shape: 12, start: 11, depth: null, through: true, side: "inside" },
          { shape: 10, start: 0, depth: 6, through: false, nothingToCut: "Shape 10 has nothing to cut: its floor is not below its top." },
        ],
      });
    },
  },
}));

import type { Design, Feature, PlacedModel, Project, Ring, Step, Tool } from "../core/types";
import { newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const feature = (key: string, extra: Partial<Feature> = {}): Feature => ({ model: 1, key, kind: "area", floor: 7, ...extra });
const endMill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, cutting: [] } as unknown as Tool;
const vbit = { id: "v", name: "V", kind: "v_bit", diameter: 6, tipAngle: 90, shankDiameter: 6, flutes: 2, cutting: [] } as unknown as Tool;

/** A stock 18 mm thick with a drawn square (0) and the part's shapes: the top area (10), a pocket (11), a way through (12), the outline (13) and a lost shape (14). */
function app(steps: Step[] = []): Host & { now(): AppState } {
  const design: Design = {
    sourceName: "",
    width: 200,
    height: 150,
    scale: 1,
    mirror: false,
    regions: [
      { id: 0, outer: square(150, 10, 190, 40), holes: [] },
      { id: 10, layer: 1, outer: square(14, 24, 106, 96), holes: [], feature: feature("area@top", { floor: 12, open: 6 }) },
      { id: 11, layer: 1, outer: square(40, 40, 60, 60), holes: [], feature: feature("area@pocket", { top: 12 }) },
      { id: 12, layer: 1, outer: square(48, 48, 52, 52), holes: [], feature: feature("area@way", { floor: 0, top: 7, hole: { diameter: 4, end: "through" } }) },
      { id: 13, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: feature("outline@0", { kind: "outline", floor: 0 }) },
      { id: 14, layer: 1, outer: square(70, 40, 80, 50), holes: [], feature: feature("area@gone", { lost: true }) },
      { id: 16, layer: 1, outer: square(85, 40, 88, 43), holes: [], feature: feature("hole@pin", { kind: "hole", floor: 2, top: 12, hole: { diameter: 3, end: "point", angle: 118, tip: 1.4 } }) },
    ],
    layers: [
      { id: 0, name: "Layer 1" },
      { id: 1, name: "bracket.step", locked: true, model: 1 },
    ],
    models: [part],
  };
  const project = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 }, steps } as Project;
  let state: AppState = { ...initial, ready: true, tools: [endMill, vbit], project };
  return {
    state: () => state,
    now: () => state,
    preview: (action: Action) => reducer(state, action),
    apply: async (action: Action) => (state = reducer(state, action)),
  };
}

async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

describe("an agent told of a part's shapes", () => {
  it("is told each one's heights as depths below the surface, and what it is", async () => {
    const shapes = (await run(app(), "project_get", {})).shapes as Record<string, unknown>[];
    const of = (id: number) => shapes.find((s) => s.id === id)!;
    expect(of(10)).toMatchObject({ model: 1, kind: "area", from: 0, to: 6, openMargin: 6 });
    expect(of(11)).toMatchObject({ from: 6, to: 11 });
    expect(of(12)).toMatchObject({ from: 11, to: "through", hole: { diameter: 4, end: "through" } });
    expect(of(13)).toMatchObject({ kind: "outline", from: 0, to: "through" });
    expect(of(14)).toMatchObject({ lost: true });
    // A hole ending in a point: to its point, 16.6 mm, with where its full width ends, 16 mm.
    expect(of(16)).toMatchObject({ kind: "hole", from: 6, to: 16.6, fullWidthTo: 16 });
    expect("from" in of(0)).toBe(false);
  });
});

describe("an agent adding a step on a part's shapes", () => {
  it("has it tied to the model, and is told what it cuts of each shape", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [11, 12, 10], task: { clearingToolIds: ["m"] } });
    expect(added.step.task.fromModel).toEqual({});
    expect(added.step.cuts).toEqual([
      { shape: 11, from: 6, to: 11 },
      { shape: 12, from: 11, to: "through" },
      { shape: 10, from: 0, to: 6, nothingToCut: "Shape 10 has nothing to cut: its floor is not below its top." },
    ]);
    expect(host.now().project.steps[0].task).toMatchObject({ fromModel: {} });
  });

  it("is refused a part's shapes with drawn ones, and in an inlay, with nothing added", async () => {
    const host = app();
    expect((await run(host, "step_add", { type: "contour", shapeIds: [0, 13] })).refused).toBe("Model shapes and drawn shapes: not in one operation.");
    expect((await run(host, "step_add", { type: "flat", shapeIds: [11] })).refused).toBe("Shape 11 is the model's: an inlay is for drawn shapes.");
    expect((await run(host, "step_add", { type: "pocket", shapeIds: [14] })).refused).toBe("Shape 14 is lost: the part as it stands has no such shape.");
    expect(host.now().project.steps).toEqual([]);
  });

  it("takes a contour tied to the model with a V-bit where nothing goes through, and is not asked for a depth it does not use", async () => {
    const added = await run(app(), "step_add", { type: "contour", shapeIds: [11], task: { toolId: "v", depth: null } });
    expect(added.step.task).toMatchObject({ toolId: "v", fromModel: {} });
    expect(added.became).toBe("tied to the model");
  });

  it("is refused a V-bit on a tied contour that cuts right through, in words that say what to do", async () => {
    const host = app();
    expect((await run(host, "step_add", { type: "contour", shapeIds: [13], task: { toolId: "v", depth: null } })).refused).toBe(
      "Shape 13 goes right through the stock, which a V-bit does not cut: choose an end mill, or take it out.",
    );
    const added = await run(host, "step_add", { type: "contour", shapeIds: [11], task: { toolId: "v" } });
    expect((await run(host, "step_update", { id: added.step.id, shapeIds: [11, 12] })).refused).toBe(
      "Shape 12 goes right through the stock, which a V-bit does not cut: choose an end mill, or take it out.",
    );
    expect((await run(host, "step_update", { id: added.step.id, shapeIds: [11, 12], task: { toolId: "m" } })).step.task.toolId).toBe("m");
  });

  it("adds a step on drawn shapes as before, untied", async () => {
    const added = await run(app(), "step_add", { type: "pocket", shapeIds: [0] });
    expect("fromModel" in added.step.task).toBe(false);
    expect("cuts" in added.step).toBe(false);
  });
});

describe("an agent changing a tied step", () => {
  const tied = (): Step => ({ ...newStep("pocket", [11], [], initial.project.setup), id: "p", task: { type: "pocket", depth: 2, pattern: "offset", clearingToolIds: ["m"], fromModel: { built: { "11": [6, 11] } } } });

  it("sets what is left above the floors and where the tool may go at open edges, keeping what was built", async () => {
    const host = app([tied()]);
    const changed = await run(host, "step_update", { id: "p", task: { fromModel: { leave: 0.5, openEdges: "inside" } } });
    expect(changed.step.task.fromModel).toEqual({ built: { "11": [6, 11] }, leave: 0.5, openEdges: "inside" });
    const back = await run(host, "step_update", { id: "p", task: { fromModel: { leave: 0, openEdges: "outside" } } });
    expect(back.step.task.fromModel).toEqual({ built: { "11": [6, 11] } });
  });

  it("is refused a leave out of range, a setting it does not have, and a drawn shape", async () => {
    const host = app([tied()]);
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { leave: 11 } } })).refused).toBe("task.fromModel.leave must be a number from 0 to 10.");
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { openEdges: "past" } } })).refused).toBe('task.fromModel.openEdges must be "outside" or "inside".');
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { built: {} } } })).refused).toBe("task.fromModel.built is not a setting: it has leave and openEdges.");
    expect((await run(host, "step_update", { id: "p", shapeIds: [11, 0] })).refused).toBe("Model shapes and drawn shapes: not in one operation.");
    expect((await run(host, "step_update", { id: "p", task: { fromModel: "yes" } })).refused).toBe("task.fromModel must be an object, { leave, openEdges }, or null.");
  });

  it("is refused an untie while it is on a model's shapes, and ties a step on drawn shapes to the model only on a model's shapes", async () => {
    const host = app([tied(), { ...newStep("pocket", [0], [], initial.project.setup), id: "d" }]);
    expect((await run(host, "step_update", { id: "p", task: { fromModel: null } })).refused).toBe(
      "A step on a model's shapes takes its heights from the model: take the shapes out, with shapeIds, to make it a step on drawn shapes.",
    );
    // Its shapes taken out and drawn ones given, it is a step on drawn shapes, and is told so.
    const drawn = await run(host, "step_update", { id: "p", shapeIds: [0] });
    expect("fromModel" in drawn.step.task).toBe(false);
    expect(drawn.became).toBe("cut to its own numbers");
    expect((await run(host, "step_update", { id: "d", task: { fromModel: {} } })).refused).toBe("task.fromModel is for a model's shapes, and this step has drawn shapes: choose the model's shapes.");
    // Given a model's shapes, the step on drawn shapes is tied, and is told so.
    const now = await run(host, "step_update", { id: "d", shapeIds: [11] });
    expect(now.step.task.fromModel).toEqual({});
    expect(now.became).toBe("tied to the model");
    // And drawn ones again untie it.
    expect("fromModel" in (await run(host, "step_update", { id: "d", shapeIds: [0] })).step.task).toBe(false);
  });

  it("keeps the typed numbers it does not use to the rules the core holds them to, so that the project is never locked", async () => {
    const host = app([tied()]);
    expect((await run(host, "step_update", { id: "p", task: { depth: 0 } })).refused).toBe("task.depth must be a number greater than 0.");
    expect((await run(host, "step_update", { id: "p", task: { startDepth: -1 } })).refused).toBe("task.startDepth must be a number, 0 or more.");
  });

  it("is refused what is left above floors on a chamfer, and the open edges on a drilling or a chamfer", async () => {
    const chamfer: Step = { ...newStep("chamfer", [11], [], initial.project.setup), id: "c" };
    const drill: Step = { ...newStep("drill", [12], [], initial.project.setup), id: "h" };
    const host = app([{ ...chamfer, task: { ...chamfer.task, fromModel: {} } as Step["task"] }, { ...drill, task: { ...drill.task, fromModel: {} } as Step["task"] }]);
    expect((await run(host, "step_update", { id: "c", task: { fromModel: { leave: 1 } } })).refused).toBe("task.fromModel.leave is not for a chamfer: it shapes each edge whole, and leaves nothing above a floor.");
    expect((await run(host, "step_update", { id: "h", task: { fromModel: { openEdges: "inside" } } })).refused).toBe("task.fromModel.openEdges is for a pocket or a contour: a drilling or a chamfer does not run out past a part's open edges.");
    expect((await run(host, "step_update", { id: "h", task: { fromModel: { leave: 1 } } })).step.task.fromModel).toEqual({ leave: 1 });
  });

  it("is told what the core said when it could not read the step", async () => {
    const host = app([{ ...tied(), id: "broken" }]);
    const steps = (await run(host, "project_get", {})).steps;
    expect(steps[0].cutsError).toBe('operation "Pocket 1": depth must be greater than 0');
    expect("cuts" in steps[0]).toBe(false);
  });

  it("is told why a step cannot be cut as it is", async () => {
    const host = app([{ ...tied(), id: "refused", regionIds: [11, 14] }]);
    const steps = (await run(host, "project_get", {})).steps;
    expect(steps[0].refused).toEqual(["1 of its shapes is not in the model's new file (shape 14): take it out, or choose another."]);
  });
});

describe("what an agent reads of the settings", () => {
  it("names fromModel among a pocket's, a contour's, a chamfer's and a drilling's, and not an inlay's", async () => {
    const types = (await run(app(), "step_settings", {})).types as { type: string; optional: string[]; settings: Record<string, string> }[];
    for (const type of ["pocket", "contour", "chamfer", "drill"]) {
      const one = types.find((t) => t.type === type)!;
      expect(one.optional, type).toContain("fromModel");
      expect(one.settings.fromModel, type).toContain("leave");
    }
    expect(types.find((t) => t.type === "flat")!.optional).not.toContain("fromModel");
  });
});
