// An agent's commands for steps tied to the model, run against the app's own
// reducer, with a core that answers what a step cuts and nothing else.

import { describe, expect, it, vi } from "vitest";

/** The made-up build of a step, as the core gives it: a file with the note of what changed since the step was last generated. */
const NOTE = "Since it was last generated: shape 11 is cut 11 mm deep, was 10.";
const BUILT = { fileName: "p.nc", gcode: "", stock: { width: 200, height: 150, thickness: 18 }, stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, perTool: [] }, before: [], warnings: [], notes: [NOTE], narrow: [] };

/** The made-up stock step by step of a project whose one step is the one generated before, "changed": its file made. */
const STEPS = (stepId: string) => ({
  cell: 1, nx: 1, ny: 1, simulatedCell: 1, thickness: 18, glued: [], parts: [], snapshots: [],
  files: [{ stepIds: [stepId], built: BUILT, complete: true, errors: [], problems: [] }],
  steps: [{ stepId, byHand: false, file: 0, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: BUILT.stats, path: new Float32Array() }],
});

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string, project: { steps: { id: string }[] }) =>
      method === "previewPart"
        ? Promise.resolve({ built: BUILT, problems: [] })
        : method === "stockTimeline"
          ? Promise.resolve(STEPS(project.steps[0].id))
          : Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string, _project: unknown, stepId: string) => {
      // The maps of the parts: the core lacks none, so that the stock is asked for at once.
      if (method === "modelMapsLacking" || method === "buildPartsLacking") return Promise.resolve([]);
      if (method !== "stepCuts") return Promise.reject(new Error("no core in a test"));
      // A step generated before: the pocket is cut deeper now than then, the way through as it was.
      if (stepId === "changed")
        return Promise.resolve({
          cuts: [
            { shape: 11, start: 6, depth: 11, through: false, side: "inside", recorded: [6, 11], was: [6, 10] },
            { shape: 12, start: 11, depth: null, through: true, side: "inside", recorded: [11, 18] },
          ],
        });
      // A depth typed for the way through, short of the bottom, and for the pocket past it.
      if (stepId === "typed")
        return Promise.resolve({
          cuts: [
            { shape: 11, start: 6, depth: 19, through: true, side: "inside", end: 19, part: { depth: 11, through: false }, partEnd: 11 },
            { shape: 12, start: 11, depth: 15, through: false, side: "inside", end: 15, part: { depth: null, through: true }, partEnd: 18.2 },
          ],
        });
      // A chamfer with a bevel's width typed for its edge.
      if (stepId === "bevel") return Promise.resolve({ cuts: [{ shape: 17, start: 0, depth: null, through: false, side: "outside", width: 2.9 }] });
      if (stepId === "broken") return Promise.reject(new Error('operation "Pocket 1": depth must be greater than 0'));
      if (stepId === "refused") return Promise.resolve({ refused: ["1 of its shapes is not in the part's new STEP file (shape 14): take it out, or choose another."] });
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

import type { Design, DesignRegion, Feature, PlacedModel, Project, Ring, Step, Tool } from "../core/types";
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
function app(steps: Step[] = [], more: DesignRegion[] = []): Host & { now(): AppState } {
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
      { id: 13, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: feature("outline@0", { kind: "outline", floor: 0, areas: [{ outer: square(20, 30, 100, 90), floor: 12, open: true }, { outer: square(40, 40, 60, 60), top: 12, floor: 7 }] }) },
      { id: 14, layer: 1, outer: square(70, 40, 80, 50), holes: [], feature: feature("area@gone", { lost: true }) },
      { id: 16, layer: 1, outer: square(85, 40, 88, 43), holes: [], feature: feature("hole@pin", { kind: "hole", floor: 2, top: 12, hole: { diameter: 3, end: "point", angle: 118, tip: 1.4 } }) },
      ...more,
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

/** A step's tie to the model as the page holds it. */
const tieOfHost = (host: Host & { now(): AppState }, id: string) => {
  const task = host.now().project.steps.find((s) => s.id === id)?.task;
  return task && "fromModel" in task ? task.fromModel : undefined;
};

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
    expect(of(13)).toMatchObject({ kind: "outline", from: 0, to: "through", areas: 2 });
    // The outline's areas are told by how many, not point by point.
    expect(JSON.stringify(of(13))).not.toContain("outer");
    expect(of(14)).toMatchObject({ lost: true });
    // A hole ending in a point: to its point, 16.6 mm, with where its full width ends, 16 mm.
    expect(of(16)).toMatchObject({ kind: "hole", from: 6, to: 16.6, fullWidthTo: 16 });
    expect("from" in of(0)).toBe(false);
  });
});

describe("an agent adding a step on a part's shapes", () => {
  it("has a pocket on the outline take a margin, checked as step_update checks it", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [13], task: { fromModel: { margin: 0 } } });
    expect(added.step.task.fromModel).toEqual({ margin: 0 });
    expect(added.became).toBe("tied to the model");
    expect((await run(host, "step_add", { type: "pocket", shapeIds: [13], task: { fromModel: { margin: 2000 } } })).refused).toBe("task.fromModel.margin must be a number from 0 to 1000.");
    // A contour on the outline has no margin; on an area open to the side from before version 8, it has.
    expect((await run(host, "step_add", { type: "contour", shapeIds: [13], task: { fromModel: { margin: 0 } } })).refused).toBe("task.fromModel.margin is for a pocket on a part's outline.");
    expect((await run(host, "step_add", { type: "contour", shapeIds: [10], task: { fromModel: { margin: 0 } } })).step.task.fromModel).toEqual({ margin: 0 });
    expect((await run(host, "step_add", { type: "contour", shapeIds: [13], task: { fromModel: { margin: 6 } } })).step.task.fromModel).toEqual({});
    expect((await run(host, "step_add", { type: "drill", shapeIds: [12], task: { fromModel: { margin: 3 } } })).refused).toBe("task.fromModel.margin is for a pocket on a part's outline.");
  });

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
    expect((await run(host, "step_add", { type: "contour", shapeIds: [0, 13] })).refused).toBe("The part's shapes and drawn shapes: not in one operation.");
    expect((await run(host, "step_add", { type: "flat", shapeIds: [11] })).refused).toBe("Shape 11 is the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock.");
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

  it("sets the margin round the part, keeping what was built, and takes an old leave away", async () => {
    const old: Step = { ...tied(), task: { ...tied().task, fromModel: { built: { "11": [6, 11] }, leave: 0.5 } } as Step["task"] };
    const host = app([old]);
    const changed = await run(host, "step_update", { id: "p", task: { fromModel: { margin: 0 } } });
    expect(changed.step.task.fromModel).toEqual({ built: { "11": [6, 11] }, leave: 0.5, margin: 0 });
    const wide = await run(host, "step_update", { id: "p", task: { fromModel: { margin: 12.5 } } });
    expect(wide.step.task.fromModel).toEqual({ built: { "11": [6, 11] }, leave: 0.5, margin: 12.5 });
    // At its usual value the margin is left out, as the file leaves it out; a leave given as 0 or null goes.
    const back = await run(host, "step_update", { id: "p", task: { fromModel: { leave: 0, margin: 6 } } });
    expect(back.step.task.fromModel).toEqual({ built: { "11": [6, 11] } });
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { margin: 3 } } })).step.task.fromModel.margin).toBe(3);
    expect("margin" in (await run(host, "step_update", { id: "p", task: { fromModel: { margin: null } } })).step.task.fromModel).toBe(false);
  });

  it("is refused a leave, with what to type in its place, a setting it does not have, and a drawn shape", async () => {
    const host = app([tied()]);
    for (const leave of [0.5, 11]) {
      const refused = (await run(host, "step_update", { id: "p", task: { fromModel: { leave } } })).refused as string;
      expect(refused).toMatch(/^task\.fromModel\.leave is gone: type where each cut ends instead, as depths .* levelCuts/);
    }
    for (const margin of [-1, 1000.5, NaN, "6"]) {
      expect((await run(host, "step_update", { id: "p", task: { fromModel: { margin } } })).refused).toBe("task.fromModel.margin must be a number from 0 to 1000.");
    }
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { openEdges: "inside" } } })).refused).toBe("task.fromModel.openEdges is not a setting: it has margin, starts, depths, levelCuts, widths and toModel.");
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { built: {} } } })).refused).toBe("task.fromModel.built is not a setting: it has margin, starts, depths, levelCuts, widths and toModel.");
    expect((await run(host, "step_update", { id: "p", shapeIds: [11, 0] })).refused).toBe("The part's shapes and drawn shapes: not in one operation.");
    expect((await run(host, "step_update", { id: "p", task: { fromModel: "yes" } })).refused).toBe("task.fromModel must be an object, { margin, starts, depths, levelCuts, widths, toModel }, or null.");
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

  it("types a depth for a shape of a pocket or a contour, merged over those there, and gives the part's back with null", async () => {
    const host = app([{ ...tied(), regionIds: [11, 12] }]);
    const typed = await run(host, "step_update", { id: "p", task: { fromModel: { depths: { "12": 9 } } } });
    expect(typed.step.task.fromModel).toEqual({ built: { "11": [6, 11] }, depths: { "12": 9 } });
    const more = await run(host, "step_update", { id: "p", task: { fromModel: { depths: { "11": 10.5 } } } });
    expect(more.step.task.fromModel.depths).toEqual({ "12": 9, "11": 10.5 });
    // Through, to 2 mm past the bottom of the stock 18 thick.
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { depths: { "12": 20 } } } })).step.task.fromModel.depths).toEqual({ "12": 20, "11": 10.5 });
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { depths: { "12": null } } } })).step.task.fromModel.depths).toEqual({ "11": 10.5 });
    expect("depths" in (await run(host, "step_update", { id: "p", task: { fromModel: { depths: null } } })).step.task.fromModel).toBe(false);
    // Taken out with its shape.
    await run(host, "step_update", { id: "p", task: { fromModel: { depths: { "12": 9, "11": 8 } } } });
    expect((await run(host, "step_update", { id: "p", shapeIds: [11] })).step.task.fromModel.depths).toEqual({ "11": 8 });
    expect((await run(host, "project_get", {})).steps[0].task.fromModel.depths).toEqual({ "11": 8 });
    // Told of the cut, with the depth typed and where the part alone ends it.
    const typedHost = app([{ ...tied(), id: "typed", regionIds: [11, 12], task: { ...tied().task, fromModel: { depths: { "11": 19, "12": 15 } } } as Step["task"] }]);
    expect((await run(typedHost, "project_get", {})).steps[0].cuts).toEqual([
      { shape: 11, from: 6, to: "through", end: 19, typed: 19, partTo: 11 },
      { shape: 12, from: 11, to: 15, end: 15, typed: 15, partTo: "through" },
    ]);
    // Kept to the thousandth, as the page keeps it and the core judges it.
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { depths: { "11": 9.0004 } } } })).step.task.fromModel.depths).toEqual({ "11": 9 });
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { depths: { "11": 20.0004 } } } })).step.task.fromModel.depths).toEqual({ "11": 20 });
    expect((await run(host, "step_update", { id: "p", task: { fromModel: { depths: { "11": 20.0006 } } } })).refused).toMatch(/^The depth typed for shape 11 must be/);
  });

  it("keeps no depth typed that is where the part ends the cut, as the page keeps none", async () => {
    // The core says the part ends shape 12 through, at 18.2, and shape 11 at 11.
    const host = app([{ ...tied(), id: "typed", regionIds: [11, 12], task: { ...tied().task, fromModel: {} } as Step["task"] }]);
    const own = await run(host, "step_update", { id: "typed", task: { fromModel: { depths: { "12": 18.2, "11": 9 } } } });
    expect(own.step.task.fromModel.depths).toEqual({ "11": 9 });
    const both = await run(host, "step_update", { id: "typed", task: { fromModel: { depths: { "11": 11.0004 } } } });
    expect("depths" in both.step.task.fromModel).toBe(false);
    // Where the core cannot say, what is typed is kept.
    const broken = app([{ ...tied(), id: "broken", regionIds: [11], task: { ...tied().task, fromModel: {} } as Step["task"] }]);
    expect((await run(broken, "step_update", { id: "broken", task: { fromModel: { depths: { "11": 11 } } } })).step.task.fromModel.depths).toEqual({ "11": 11 });
  });

  it("is refused a depth where none is taken, out of range, or for a shape it does not hold", async () => {
    const chamfer: Step = { ...newStep("chamfer", [11], [], initial.project.setup), id: "c" };
    const host = app([{ ...tied(), regionIds: [11, 13] }, { ...chamfer, task: { ...chamfer.task, fromModel: {} } as Step["task"] }]);
    const depths = (id: string, depths: unknown) => run(host, "step_update", { id, task: { fromModel: { depths } } });
    expect((await depths("p", { "11": 20.5 })).refused).toBe("The depth typed for shape 11 must be a number more than 0 and at most 20 mm, 2 mm past the stock's bottom.");
    for (const bad of [0, -1, "9", NaN])
      expect((await depths("p", { "11": bad })).refused).toBe("task.fromModel.depths.11 must be a depth in mm, more than 0 and at most 2 mm past the stock's bottom, or null for the part's own.");
    expect((await depths("p", { "12": 9 })).refused).toBe("Shape 12 is not among the step's shapes: name it in shapeIds too.");
    expect((await depths("p", { "13": 9 })).refused).toBe(
      "Shape 13 is the part's outline, and a pocket on it clears each level to its own floor: pick the levels to clear, with levels.",
    );
    // A shape's id other than as the file has it, which the file would not read.
    for (const id of ["11.0", "+11", "011", " 11"]) {
      expect((await depths("p", { [id]: 9 })).refused, id).toBe(`"${id}" is not a shape id: give each shape's id as a whole number, as "12".`);
      expect((await run(host, "step_add", { type: "pocket", shapeIds: [11], task: { fromModel: { depths: { [id]: 9 } } } })).refused, id).toBe(
        `"${id}" is not a shape id: give each shape's id as a whole number, as "12".`,
      );
    }
    // "__proto__" as an agent's JSON gives it: refused, not lost.
    const proto = JSON.parse('{"depths":{"__proto__":5}}') as { depths: unknown };
    expect((await depths("p", proto.depths)).refused).toBe(`"__proto__" is not a shape id: give each shape's id as a whole number, as "12".`);
    expect((await depths("p", [9])).refused).toBe('task.fromModel.depths must be an object of depths in mm by shape id, as { "12": 9 }, or null.');
    expect((await depths("c", { "11": 3 })).refused).toBe(
      "task.fromModel.depths is for a pocket, a contour, a drilling or a thread: a chamfer shapes each edge from its own top, and takes a bevel's width in task.fromModel.widths.",
    );
    // Nothing was kept of what was refused.
    expect("depths" in (tieOfHost(host, "p") ?? {})).toBe(false);
  });

  it("keeps the typed numbers it does not use to the rules the core holds them to, so that the project is never locked", async () => {
    const host = app([tied()]);
    expect((await run(host, "step_update", { id: "p", task: { depth: 0 } })).refused).toBe("task.depth must be a number greater than 0.");
    expect((await run(host, "step_update", { id: "p", task: { startDepth: -1 } })).refused).toBe("task.startDepth must be a number, 0 or more.");
  });

  it("is refused a leave on any step, and a margin on a drilling or a chamfer", async () => {
    const chamfer: Step = { ...newStep("chamfer", [11], [], initial.project.setup), id: "c" };
    const drill: Step = { ...newStep("drill", [12], [], initial.project.setup), id: "h" };
    const host = app([{ ...chamfer, task: { ...chamfer.task, fromModel: {} } as Step["task"] }, { ...drill, task: { ...drill.task, fromModel: {} } as Step["task"] }]);
    expect((await run(host, "step_update", { id: "c", task: { fromModel: { leave: 1 } } })).refused).toMatch(/^task\.fromModel\.leave is gone/);
    expect((await run(host, "step_update", { id: "h", task: { fromModel: { margin: 0 } } })).refused).toBe("task.fromModel.margin is for a pocket on a part's outline.");
    expect((await run(host, "step_update", { id: "c", task: { fromModel: { margin: 8 } } })).refused).toBe("task.fromModel.margin is for a pocket on a part's outline.");
    expect((await run(host, "step_update", { id: "h", task: { fromModel: { leave: 1 } } })).refused).toMatch(/^task\.fromModel\.leave is gone/);
  });

  it("is told what the core said when it could not read the step", async () => {
    const host = app([{ ...tied(), id: "broken" }]);
    const steps = (await run(host, "project_get", {})).steps;
    expect(steps[0].cutsError).toBe('operation "Pocket 1": depth must be greater than 0');
    expect("cuts" in steps[0]).toBe(false);
  });

  it("is told what a step cuts otherwise than when it was last generated, and nothing of a step that cuts as it did", async () => {
    const host = app([{ ...tied(), id: "changed", regionIds: [11, 12] }, tied()]);
    const steps = (await run(host, "project_get", {})).steps;
    expect(steps[0].changedSinceBuilt).toEqual([{ shape: 11, was: { from: 6, to: 10 }, now: { from: 6, to: 11 } }]);
    expect("changedSinceBuilt" in steps[1]).toBe(false);
  });

  it("has what a step cuts recorded when it builds it, and is told the note of what changed among the file's notes", async () => {
    const host = app([{ ...tied(), id: "changed", regionIds: [11, 12] }]);
    // The end mill with a row to cut with, so that the step has all it needs.
    const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
    await host.apply({ type: "setTools", tools: host.now().tools.map((t) => (t.id === "m" ? { ...t, cutting: [row] } : t)) } as Action);
    const built = await run(host, "step_build", { id: "changed" });
    expect(built.parts.pocket.notes).toEqual([NOTE]);
    expect((host.now().project.steps[0].task as { fromModel?: unknown }).fromModel).toEqual({ built: { "11": [6, 11], "12": [11, 18] }, builtStock: 18 });
    // The files just made are of the project as it is now, the record aside: not stale.
    expect(host.now().output?.project).toBe(host.now().project);
  });

  it("has what a step cuts recorded when it asks for the stock step by step, or for the files, and not when it only reads", async () => {
    const recorded = (host: ReturnType<typeof app>) => (host.now().project.steps[0].task as { fromModel?: { built?: unknown } }).fromModel?.built;
    const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
    const ready = async () => {
      const host = app([{ ...tied(), id: "changed", regionIds: [11, 12] }]);
      await host.apply({ type: "setTools", tools: host.now().tools.map((t) => (t.id === "m" ? { ...t, cutting: [row] } : t)) } as Action);
      return host;
    };
    const read = await ready();
    await run(read, "project_get", {});
    expect(recorded(read)).toEqual({ "11": [6, 11] });
    const built = await ready();
    const timeline = await run(built, "timeline_build", {});
    expect(timeline.files[0].notes).toEqual([NOTE]);
    expect(recorded(built)).toEqual({ "11": [6, 11], "12": [11, 18] });
    // The stock step by step just worked out is of the project as it is now: not stale.
    expect(built.now().timeline?.project).toBe(built.now().project);
    const exported = await ready();
    const files = await run(exported, "gcode_export", {});
    expect(recorded(exported)).toEqual({ "11": [6, 11], "12": [11, 18] });
    // The server keeps a folder given for the project by its id: the export names it.
    expect(files.project).toEqual({ id: exported.now().project.id, name: exported.now().project.name });
  });

  it("is told why a step cannot be cut as it is", async () => {
    const host = app([{ ...tied(), id: "refused", regionIds: [11, 14] }]);
    const steps = (await run(host, "project_get", {})).steps;
    expect(steps[0].refused).toEqual(["1 of its shapes is not in the part's new STEP file (shape 14): take it out, or choose another."]);
  });
});

describe("what an agent reads of the settings", () => {
  it("names fromModel among a pocket's, a contour's, a chamfer's and a drilling's, and not an inlay's", async () => {
    const types = (await run(app(), "step_settings", {})).types as { type: string; optional: string[]; settings: Record<string, string> }[];
    for (const type of ["pocket", "contour", "chamfer", "drill", "thread"]) {
      const one = types.find((t) => t.type === type)!;
      expect(one.optional, type).toContain("fromModel");
      expect(one.settings.fromModel, type).toContain("leave");
    }
    expect(types.find((t) => t.type === "flat")!.optional).not.toContain("fromModel");
  });
});

describe("an agent told of a chamfer tied to the model", () => {
  it("is told no side or width, which the edges give, in project_get and in what step_add and step_update answer; a drawn one is told both", async () => {
    const made: Step = { ...newStep("chamfer", [11], [], initial.project.setup), id: "c" };
    const drawn: Step = { ...newStep("chamfer", [0], [], initial.project.setup), id: "d" };
    const host = app([{ ...made, task: { ...made.task, fromModel: {} } as Step["task"] }, drawn]);
    const steps = (await run(host, "project_get", {})).steps as { id: string; task: Record<string, unknown> }[];
    const tied = steps.find((s) => s.id === "c")!.task;
    expect(tied.type).toBe("chamfer");
    expect(tied).not.toHaveProperty("side");
    expect(tied).not.toHaveProperty("width");
    expect(tied.fromModel).toEqual({});
    const own = steps.find((s) => s.id === "d")!.task;
    expect([own.side, own.width]).toEqual(["outside", made.task.type === "chamfer" ? made.task.width : NaN]);
    // What the step holds stays as it was: kept, unused.
    const kept = host.now().project.steps.find((s) => s.id === "c")!.task;
    expect(kept.type === "chamfer" && [kept.side, kept.width]).toEqual(["outside", made.task.type === "chamfer" ? made.task.width : NaN]);
    const updated = await run(host, "step_update", { id: "c", task: { tipClearance: 0.3 } });
    expect(updated.step.task).not.toHaveProperty("side");
    expect(updated.step.task).not.toHaveProperty("width");
    const added = await run(host, "step_add", { type: "chamfer", shapeIds: [11] });
    expect(added.became).toBe("tied to the model");
    expect(added.step.task).not.toHaveProperty("side");
    expect(added.step.task).not.toHaveProperty("width");
  });
});

describe("an agent typing a bevel's width for a chamfer, and a depth for a drilling", () => {
  /** The part's top edge, a bevel 1.5 mm wide (17), and a rounded edge (18). */
  const edges: DesignRegion[] = [
    { id: 17, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: feature("edge@top", { kind: "edge", floor: 10.5, edge: { side: "outside", width: 1.5, angle: 45 } }) },
    { id: 18, layer: 1, outer: square(40, 40, 60, 60), holes: [], feature: feature("edge@pocket", { kind: "edge", floor: 10, top: 12, edge: { side: "inside", width: 2, radius: 2 } }) },
  ];
  const chamfer = (id = "c"): Step => {
    const made = newStep("chamfer", [17, 18], [], initial.project.setup);
    return { ...made, id, task: { ...made.task, toolId: "v", fromModel: {} } as Step["task"] };
  };

  it("keeps a width typed to the thousandth, none that is the part's own, merges them, and drops one with its shape", async () => {
    const host = app([chamfer()], edges);
    const widths = async (w: unknown) => (await run(host, "step_update", { id: "c", task: { fromModel: { widths: w } } })).step?.task.fromModel.widths;
    expect(await widths({ "17": 2.9004 })).toEqual({ "17": 2.9 });
    // The part's own is none kept.
    expect(await widths({ "17": 1.5 })).toBeUndefined();
    expect(await widths({ "17": 1 })).toEqual({ "17": 1 });
    expect(await widths({ "17": null })).toBeUndefined();
    await widths({ "17": 2 });
    expect((await run(host, "project_get", {})).steps[0].task.fromModel.widths).toEqual({ "17": 2 });
    // Taken out with its shape.
    expect("widths" in (await run(host, "step_update", { id: "c", shapeIds: [18] })).step.task.fromModel).toBe(false);
  });

  it("is refused a width for a rounded edge, one out of range, and any on a step that is no chamfer", async () => {
    const pocket: Step = { ...newStep("pocket", [11], [], initial.project.setup), id: "p", task: { type: "pocket", depth: 2, pattern: "offset", clearingToolIds: ["m"], fromModel: {} } as Step["task"] };
    const host = app([chamfer(), pocket], edges);
    const refused = async (id: string, w: unknown) => (await run(host, "step_update", { id, task: { fromModel: { widths: w } } })).refused;
    expect(await refused("c", { "18": 1 })).toBe("Shape 18 is rounded: a rounding is as wide as its bit's radius, and takes no width typed.");
    for (const bad of [0, -1, "2", 100001]) expect(await refused("c", { "17": bad })).toBe("task.fromModel.widths.17 must be a width in mm, more than 0 and at most 100000, or null for the part's own.");
    expect(await refused("c", { "11": 1 })).toBe("Shape 11 is not among the step's shapes: name it in shapeIds too.");
    expect(await refused("p", { "11": 1 })).toBe("task.fromModel.widths is for a chamfer: a bevel's width by shape id.");
    expect(await refused("c", [1])).toBe('task.fromModel.widths must be an object of widths in mm by shape id, as { "15": 2 }, or null.');
    expect("widths" in (tieOfHost(host, "c") ?? {})).toBe(false);
  });

  it("is refused a width whose bevel's foot would pass the stock's bottom, or wider than the stock, as the core refuses it", async () => {
    const host = app([chamfer()], edges);
    const refused = async (w: number) => (await run(host, "step_update", { id: "c", task: { fromModel: { widths: { "17": w } } } })).refused;
    // From the top of a stock 18 thick at 45°: 18 at most.
    expect(await refused(18.001)).toBe("The width typed for shape 17, 18.001 mm, would take its bevel's foot below the stock's bottom: type at most 18 mm.");
    expect(await refused(18)).toBeUndefined();
    expect(tieOfHost(host, "c")?.widths).toEqual({ "17": 18 });
  });

  it("cannot change a chamfer with widths to another type, and keeps its widths", async () => {
    const host = app([{ ...chamfer(), task: { ...chamfer().task, fromModel: { widths: { "17": 2 } } } as Step["task"] }], edges);
    const answer = await run(host, "step_update", { id: "c", task: { type: "pocket" } });
    // A step's type cannot change: the task's type is no setting of it.
    expect(answer.refused).toMatch(/^task\.type is not a setting of a chamfer\./);
    expect(host.now().project.steps[0].task.type).toBe("chamfer");
    expect(tieOfHost(host, "c")?.widths).toEqual({ "17": 2 });
  });

  it("is refused widths for a chamfer on drawn shapes, plainly", async () => {
    const drawn: Step = { ...newStep("chamfer", [0], [], initial.project.setup), id: "drawn" };
    const host = app([drawn], edges);
    const answer = await run(host, "step_update", { id: "drawn", task: { fromModel: { widths: { "0": 2 } } } });
    expect(answer.refused).toBe("task.fromModel is for a model's shapes, and this step has drawn shapes: choose the model's shapes.");
    expect(host.now().project.steps[0]).toEqual(drawn);
  });

  it("is told of a chamfer's cut its width as cut, and of one typed, the part's own", async () => {
    const host = app([{ ...chamfer("bevel"), regionIds: [17], task: { ...chamfer().task, fromModel: { widths: { "17": 2.9 } } } as Step["task"] }], edges);
    expect((await run(host, "project_get", {})).steps[0].cuts).toEqual([{ shape: 17, from: 0, to: null, width: 2.9, widthTyped: true, partWidth: 1.5 }]);
  });

  it("types a depth for a hole of a drilling", async () => {
    const made = newStep("drill", [16], [], initial.project.setup);
    const host = app([{ ...made, id: "d", task: { ...made.task, fromModel: {} } as Step["task"] }]);
    expect((await run(host, "step_update", { id: "d", task: { fromModel: { depths: { "16": 15 } } } })).step.task.fromModel.depths).toEqual({ "16": 15 });
    expect((await run(host, "step_update", { id: "d", task: { fromModel: { depths: { "16": 21 } } } })).refused).toMatch(/^The depth typed for shape 16 must be/);
  });
});

describe("an agent tying a thread to the part's holes", () => {
  it("ties a thread step on a part's hole, which keeps its own settings and is told as tied", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "thread", shapeIds: [16], task: { diameter: 4, pitch: 0.7 } });
    expect(added.refused).toBeUndefined();
    expect(added.became).toBe("tied to the model");
    expect(added.step.task).toMatchObject({ type: "thread", diameter: 4, pitch: 0.7, fromModel: {} });
    const steps = (await run(host, "project_get", {})).steps as { task: Record<string, unknown> }[];
    expect(steps[0].task.fromModel).toEqual({});
  });

  it("types a depth and a start for a hole of a tied thread, and takes them away again", async () => {
    const made = newStep("thread", [16], [], initial.project.setup);
    const host = app([{ ...made, id: "t", task: { ...made.task, fromModel: {} } as Step["task"] }]);
    const depth = await run(host, "step_update", { id: "t", task: { fromModel: { depths: { "16": 6 }, starts: { "16": 2 } } } });
    expect(depth.step.task.fromModel).toMatchObject({ depths: { "16": 6 }, starts: { "16": 2 } });
    expect((await run(host, "step_update", { id: "t", task: { fromModel: { depths: { "16": null } } } })).step.task.fromModel.depths).toBeUndefined();
    expect((await run(host, "step_update", { id: "t", task: { fromModel: { depths: { "16": 99 } } } })).refused).toMatch(/^The depth typed for shape 16 must be/);
  });

  it("refuses what a thread does not take of the part", async () => {
    const made = newStep("thread", [16], [], initial.project.setup);
    const host = app([{ ...made, id: "t", task: { ...made.task, fromModel: {} } as Step["task"] }]);
    expect((await run(host, "step_update", { id: "t", task: { fromModel: { widths: { "16": 2 } } } })).refused).toBeTruthy();
    expect((await run(host, "step_update", { id: "t", task: { fromModel: { margin: 3 } } })).refused).toBe("task.fromModel.margin is for a pocket on a part's outline.");
  });
});
