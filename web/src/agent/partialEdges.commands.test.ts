// An agent's commands on a bevel or rounding along part of a rim only, a shape with `edge.along`, run against the app's own reducer.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({
  core: {
    cancel: () => undefined,
    call: (method: string) => (method === "modelMapsLacking" ? Promise.resolve([]) : Promise.reject(new Error("no core in a test"))),
  },
}));

import type { Design, Feature, PlacedModel, Project, Ring, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const feature = (key: string, extra: Partial<Feature> = {}): Feature => ({ model: 1, key, kind: "area", floor: 7, ...extra });
const vbit = { id: "v", name: "V", kind: "v_bit", diameter: 6, tipAngle: 90, shankDiameter: 6, flutes: 2, cutting: [] } as unknown as Tool;

/** The part's outline (13), a pocket (11), its top edge bevelled all round (17), and two bevels along its rim: 30 (all of the front, the lower half of the right side) and 31 (round past the last point). */
function app(): Host & { now(): AppState } {
  const rim = square(20, 30, 100, 90);
  const design: Design = {
    sourceName: "",
    width: 200,
    height: 150,
    scale: 1,
    mirror: false,
    regions: [
      { id: 11, layer: 1, outer: square(40, 40, 60, 60), holes: [], feature: feature("area@pocket", { top: 12 }) },
      { id: 13, layer: 1, outer: rim, holes: [], feature: feature("outline@0", { kind: "outline", floor: 0 }) },
      { id: 17, layer: 1, outer: rim, holes: [], feature: feature("edge@top", { kind: "edge", floor: 10.5, edge: { side: "outside", width: 1.5, angle: 45 } }) },
      { id: 30, layer: 1, outer: rim, holes: [], feature: feature("edge@a", { kind: "edge", floor: 10.5, edge: { side: "outside", width: 1.5, angle: 45, along: { from: 0, to: 1.5 } } }) },
      { id: 31, layer: 1, outer: rim, holes: [], feature: feature("edge@b", { kind: "edge", floor: 10.5, edge: { side: "outside", width: 3, radius: 3, along: { from: 3.5, to: 0.25 } } }) },
    ],
    layers: [
      { id: 0, name: "Layer 1" },
      { id: 1, name: "bracket.step", locked: true, model: 1 },
    ],
    models: [part],
  };
  const project = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 }, steps: [] } as Project;
  let state: AppState = { ...initial, ready: true, tools: [vbit], project };
  return { state: () => state, now: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
}

async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

describe("an agent told of a bevel along part of a rim", () => {
  it("is told the stretch on the shape's edge: its places, length and the two ends on the stock", async () => {
    const said = await run(app(), "project_get", {});
    const of = (id: number) => (said.shapes as Record<string, any>[]).find((s) => s.id === id)!;
    expect(of(30).edge).toMatchObject({ side: "outside", width: 1.5, angle: 45, vBitAngle: 90 });
    expect(of(30).edge.along).toEqual({ from: 0, to: 1.5, length: 110, fromPoint: { x: 20, y: 30 }, toPoint: { x: 100, y: 60 } });
    // Round past the last point: the left side's lower part and a quarter of the front.
    expect(of(31).edge.along).toEqual({ from: 3.5, to: 0.25, length: 50, fromPoint: { x: 20, y: 60 }, toPoint: { x: 40, y: 30 } });
    expect(of(31).edge.radius).toBe(3);
    // A bevel all the way round has none, and the box of a shape with one is its whole rim's.
    expect(of(17).edge).not.toHaveProperty("along");
    expect(of(30)).toMatchObject({ x: 20, y: 30, width: 80, height: 60 });
  });

  it("counts them among the part's shapes, as whole bevels are", async () => {
    const said = await run(app(), "project_get", {});
    expect(said.shapeCount).toBe(5);
    expect(said.models[0]).toMatchObject({ shapes: 5 });
  });
});

describe("an agent putting a bevel along part of a rim into a step", () => {
  it("has a chamfer take it by its id, as any bevel", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "chamfer", shapeIds: [30, 31], task: { toolId: "v" } });
    expect(added.refused).toBeUndefined();
    expect(added.became).toBe("tied to the model");
    expect(host.now().project.steps[0].regionIds).toEqual([30, 31]);
    const updated = await run(host, "step_update", { id: added.step.id, shapeIds: [30, 17] });
    expect(updated.refused).toBeUndefined();
    expect(host.now().project.steps[0].regionIds).toEqual([30, 17]);
  });

  it("is refused a contour, a pocket or a drilling on one, in the core's words, with nothing added, where a contour takes a bevel all the way round", async () => {
    const host = app();
    for (const [type, operation] of [["contour", "contour"], ["pocket", "pocket"], ["drill", "drilling"]]) {
      expect((await run(host, "step_add", { type, shapeIds: [30] })).refused, type).toBe(`Shape 30 is a bevel or rounding along part of its rim, which a ${operation} with depths from the part does not cut.`);
    }
    expect(host.now().project.steps).toEqual([]);
    expect((await run(host, "step_add", { type: "contour", shapeIds: [17] })).refused).toBeUndefined();
    const added = host.now().project.steps[0];
    expect((await run(host, "step_update", { id: added.id, shapeIds: [17, 31] })).refused).toBe("Shape 31 is a bevel or rounding along part of its rim, which a contour with depths from the part does not cut.");
    expect(host.now().project.steps[0].regionIds).toEqual([17]);
  });
});
