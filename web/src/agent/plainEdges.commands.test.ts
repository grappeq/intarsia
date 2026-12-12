// An agent's commands on a part's plain edges, its sharp rims, run against the app's own reducer, with a core that answers what a
// chamfer cuts of them and nothing else.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({
  core: {
    cancel: () => undefined,
    call: (method: string, _project: unknown, stepId: string) => {
      if (method === "modelMapsLacking" || method === "buildPartsLacking") return Promise.resolve([]);
      if (method !== "stepCuts") return Promise.reject(new Error("no core in a test"));
      // A chamfer on a bevelled edge and two plain edges: one bevelled to the step's width, one to a width typed for it.
      if (stepId === "said")
        return Promise.resolve({
          cuts: [
            { shape: 17, start: 0, depth: null, through: false, side: "outside", width: 1.5 },
            { shape: 20, start: 6, depth: null, through: false, side: "inside", width: 1, widthFrom: "step", widest: 12 },
            { shape: 21, start: 6, depth: null, through: false, side: "inside", width: 2.5, widthFrom: "row", widest: 12 },
          ],
        });
      if (stepId === "round") return Promise.resolve({ cuts: [{ shape: 20, start: 6, depth: null, through: false, side: "inside", width: 3, widthFrom: "bit" }] });
      return Promise.resolve({ cuts: [] });
    },
  },
}));

import type { Design, Feature, PlacedModel, Project, Ring, ShapeJudged, Step, Tool } from "../core/types";
import { newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { shapesAs } from "./check";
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
const plain = (key: string, side: "inside" | "outside", floor: number): Feature => feature(key, { kind: "edge", floor, top: floor, edge: { side, width: 0 } });
const vbit = { id: "v", name: "V", kind: "v_bit", diameter: 6, tipAngle: 90, shankDiameter: 6, flutes: 2, cutting: [] } as unknown as Tool;
const round = { id: "r", name: "Round r3", kind: "corner_round", diameter: 12, cornerRadius: 3, shankDiameter: 6, flutes: 2, cutting: [] } as unknown as Tool;

/**
 * A stock 18 mm thick with the part's outline (13), a pocket (11), two ways through alike (12, 15), the part's top edge bevelled (17),
 * the plain rims of the two ways through (20, 21), 6 mm down, and the plain rim of the pocket (22), lost.
 */
function app(steps: Step[] = []): Host & { now(): AppState } {
  const design: Design = {
    sourceName: "",
    width: 200,
    height: 150,
    scale: 1,
    mirror: false,
    regions: [
      { id: 20, layer: 1, outer: square(48, 48, 52, 52), holes: [], feature: plain("plain@a", "inside", 12) },
      { id: 11, layer: 1, outer: square(40, 40, 60, 60), holes: [], feature: feature("area@pocket", { top: 12 }) },
      { id: 12, layer: 1, outer: square(48, 48, 52, 52), holes: [], feature: feature("hole@a", { kind: "hole", floor: 0, top: 12, hole: { diameter: 4, end: "through" } }) },
      { id: 13, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: feature("outline@0", { kind: "outline", floor: 0 }) },
      { id: 15, layer: 1, outer: square(68, 48, 72, 52), holes: [], feature: feature("hole@b", { kind: "hole", floor: 0, top: 12, hole: { diameter: 4, end: "through" } }) },
      { id: 17, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: feature("edge@top", { kind: "edge", floor: 10.5, edge: { side: "outside", width: 1.5, angle: 45 } }) },
      { id: 21, layer: 1, outer: square(68, 48, 72, 52), holes: [], feature: plain("plain@b", "inside", 12) },
      { id: 22, layer: 1, outer: square(40, 40, 60, 60), holes: [], feature: { ...plain("plain@pocket", "inside", 12), lost: true } },
    ],
    layers: [
      { id: 0, name: "Layer 1" },
      { id: 1, name: "bracket.step", locked: true, model: 1 },
    ],
    models: [part],
  };
  const project = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 }, steps } as Project;
  let state: AppState = { ...initial, ready: true, tools: [vbit, round], project };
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

/** A chamfer tied to the model on `ids`, its own width `width`, with the V-bit. */
const chamfer = (id: string, ids: number[], width = 1, tool = "v"): Step => {
  const made = newStep("chamfer", ids, [], initial.project.setup);
  return { ...made, id, task: { ...made.task, toolId: tool, width, fromModel: {} } as Step["task"] };
};

describe("an agent told of a part's plain edges", () => {
  it("is told them after every other shape, as an edge with its side and plain, with those alike", async () => {
    const said = await run(app(), "project_get", {});
    const ids = (said.shapes as { id: number }[]).map((s) => s.id);
    expect(ids).toEqual([11, 12, 13, 15, 17, 20, 21, 22]);
    const of = (id: number) => (said.shapes as Record<string, any>[]).find((s) => s.id === id)!;
    expect(of(20).edge).toEqual({ side: "inside", plain: true });
    expect(of(20).alike).toEqual([21]);
    expect(of(17).edge).toMatchObject({ side: "outside", width: 1.5 });
    expect(of(17).alike).toBeUndefined();
  });

  it("is told how many shapes a part has without its plain edges, and how many plain edges beside, the lost left out", async () => {
    const said = await run(app(), "project_get", {});
    expect(said.models[0]).toMatchObject({ shapes: 5, plainEdges: 2 });
    // The drawing's count, as every answer that gives one has it: its plain edges, lost or not, not among them.
    expect(said.shapeCount).toBe(5);
  });

  it("is told a tied chamfer's width only while it holds a plain edge not lost, and never its side", async () => {
    const said = await run(app([chamfer("bevel", [17], 1.2), chamfer("both", [17, 20], 1.2), chamfer("lost", [17, 22], 1.2)]), "project_get", {});
    const task = (id: string) => (said.steps as { id: string; task: Record<string, unknown> }[]).find((s) => s.id === id)!.task;
    expect(task("bevel")).not.toHaveProperty("width");
    expect(task("both").width).toBe(1.2);
    expect(task("both")).not.toHaveProperty("side");
    // A lost plain edge is cut by nothing: the width is used by none.
    expect(task("lost")).not.toHaveProperty("width");
  });

  it("is told of each plain edge's cut whose its width is, and of one typed the step's width beside", async () => {
    const said = await run(app([{ ...chamfer("said", [17, 20, 21]), task: { ...chamfer("said", [17, 20, 21]).task, fromModel: { widths: { "21": 2.5 } } } as Step["task"] }]), "project_get", {});
    expect(said.steps[0].cuts).toEqual([
      { shape: 17, from: 0, to: null, width: 1.5 },
      { shape: 20, from: 6, to: null, width: 1, widthFrom: "step" },
      { shape: 21, from: 6, to: null, width: 2.5, widthFrom: "row", widthTyped: true, stepWidth: 1 },
    ]);
    const rounded = await run(app([chamfer("round", [20], 1, "r")]), "project_get", {});
    expect(rounded.steps[0].cuts).toEqual([{ shape: 20, from: 6, to: null, width: 3, widthFrom: "bit" }]);
  });
});

describe("an agent putting a part's plain edge into a step", () => {
  it("is refused a pocket, a contour or a drilling on one, in the core's words, with nothing added", async () => {
    const host = app();
    expect((await run(host, "step_add", { type: "pocket", shapeIds: [11, 20] })).refused).toBe("Shape 20 is a plain edge, which a pocket with depths from the part does not cut.");
    expect((await run(host, "step_add", { type: "contour", shapeIds: [20] })).refused).toBe("Shape 20 is a plain edge, which a contour with depths from the part does not cut.");
    expect((await run(host, "step_add", { type: "drill", shapeIds: [12, 20] })).refused).toBe("Shape 20 is a plain edge, which a drilling with depths from the part does not cut.");
    expect(host.now().project.steps).toEqual([]);
    const added = await run(host, "step_add", { type: "drill", shapeIds: [12] });
    expect((await run(host, "step_update", { id: added.step.id, shapeIds: [12, 21] })).refused).toBe("Shape 21 is a plain edge, which a drilling with depths from the part does not cut.");
    expect(host.now().project.steps[0].regionIds).toEqual([12]);
  });

  it("has a chamfer take one, with its width and a width typed for it", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "chamfer", shapeIds: [17, 20], task: { width: 1.2, toolId: "v" } });
    expect(added.became).toBe("tied to the model");
    expect(added.step.task.width).toBe(1.2);
    const widths = async (w: unknown) => (await run(host, "step_update", { id: added.step.id, task: { fromModel: { widths: w } } })).step?.task.fromModel.widths;
    expect(await widths({ "20": 2.0004 })).toEqual({ "20": 2 });
    // The step's own is none kept, as a bevelled edge's part's own is.
    expect(await widths({ "20": 1.2 })).toBeUndefined();
    expect(await widths({ "20": 3, "17": 2 })).toEqual({ "20": 3, "17": 2 });
  });

  it("is refused a width for a plain edge whose bevel's foot would pass the stock's bottom, at the V-bit's slope", async () => {
    const host = app([chamfer("c", [20])]);
    const refused = async (w: number) => (await run(host, "step_update", { id: "c", task: { fromModel: { widths: { "20": w } } } })).refused;
    // 6 mm down in a stock 18 thick, at 45°: 12 mm at most.
    expect(await refused(12.001)).toBe("The width typed for shape 20, 12.001 mm, would take its bevel's foot below the stock's bottom: type at most 12 mm.");
    expect(await refused(12)).toBeUndefined();
  });

  it("with a corner-rounding bit, has no width held to a slope: the bit rounds the edge to its radius", async () => {
    const host = app([chamfer("c", [20], 1, "r")]);
    expect((await run(host, "step_update", { id: "c", task: { fromModel: { widths: { "20": 14 } } } })).refused).toBeUndefined();
  });
});

describe("an agent changing what a width typed for a plain edge is held by", () => {
  it("is refused a bit that makes a width typed too wide, and the width stays as it was", async () => {
    // 6 mm down in a stock 18 thick: any width with the rounding bit, 12 mm at most at the V-bit's 45°.
    const host = app([chamfer("c", [20], 1, "r")]);
    expect((await run(host, "step_update", { id: "c", task: { fromModel: { widths: { "20": 14 } } } })).refused).toBeUndefined();
    expect((await run(host, "step_update", { id: "c", task: { toolId: "v" } })).refused).toBe("The width typed for shape 20, 14 mm, would take its bevel's foot below the stock's bottom: type at most 12 mm.");
    expect(host.now().project.steps[0].task).toMatchObject({ toolId: "r", fromModel: { widths: { "20": 14 } } });
  });

  it("drops a width typed when the step's own width is made the same", async () => {
    const host = app([{ ...chamfer("c", [20], 1), task: { ...chamfer("c", [20], 1).task, fromModel: { widths: { "20": 2 } } } as Step["task"] }]);
    const answer = await run(host, "step_update", { id: "c", task: { width: 2 } });
    expect(answer.step.task.fromModel).toEqual({});
    expect(answer.step.task.width).toBe(2);
  });
});

describe("the check of the stock against a part", () => {
  it("counts no plain edge among the part's shapes", () => {
    const judged = (shape: number, kind: ShapeJudged["kind"], verdict: ShapeJudged["verdict"]): ShapeJudged => ({ shape, kind, verdict, cells: verdict === "noCells" ? 0 : 10, share: 0, shareInside: null, most: null }) as ShapeJudged;
    const project = { design: app().now().project.design } as Pick<Project, "design">;
    const said = shapesAs([judged(11, "area", "cut"), judged(17, "edge", "cut"), judged(20, "edge", "noCells"), judged(21, "edge", "noCells"), judged(12, "hole", "cut")], project);
    expect(said).toMatchObject({ cut: 3, withNoCells: 0, notCutOrPartlyCut: 0 });
  });
});
