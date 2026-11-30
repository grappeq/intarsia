// An agent's commands and the shapes of parts: a drawing replaced beside a
// part, a model's shape whose part is gone, and what is counted. Run
// against the app's own reducer; the core reads a drawing that is made up.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({
  core: {
    call: (method: string) => {
      if (method !== "importSvg") return Promise.reject(new Error("no core in a test"));
      const regions = [{ id: 0, outer: [[0, 0], [10, 0], [10, 10], [0, 10]], holes: [] }];
      const report = { unsupported: [], unitNote: null, openOutlines: 0, hiddenLayers: [], hasText: false, images: 0, specks: 0, joinable: null, joinedAt: null };
      return Promise.resolve({ design: { sourceName: "new.svg", width: 100, height: 80, scale: 1, mirror: false, regions }, report });
    },
  },
}));

import type { Design, FoundShape, PlacedModel, Project, Ring } from "../core/types";
import { withFeatures } from "../model/features";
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
const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "c".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12], ...extra });
const found: FoundShape[] = [
  { outer: square(20, 30, 100, 90), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } },
  { outer: square(40, 40, 60, 50), holes: [], feature: { model: 1, key: "area@7", kind: "area", floor: 7 } },
];

/** A stock with a drawn square (0), the part's outline (1) and pocket (2), a pocket step on the part's pocket, and a host that changes it as the page would. */
function app(change: (design: Design) => Design = (d) => d): Host & { now(): AppState } {
  const drawn: Design = { sourceName: "plate.svg", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: square(150, 10, 190, 40), holes: [] }], models: [part()] };
  const project = { ...initial.project, design: change(withFeatures(drawn, 1, found, [])) } as Project;
  const step = { ...newStep("pocket", [2], [], project.setup), id: "pocket", name: "Pocket" };
  let state: AppState = { ...initial, ready: true, project: { ...project, steps: [step] } };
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

describe("an agent replacing the drawing beside a part", () => {
  it("keeps the part with its shapes and its layer, takes every step away, also those on the part's shapes, and counts only what came in", async () => {
    const host = app();
    const brought = await run(host, "drawing_import", { file: { name: "new.svg", text: "<svg/>" }, replace: true });
    expect(brought.added).toBe(1);
    expect(brought.shapes.map((s: { id: number }) => s.id)).toEqual([0]);
    const design = host.now().project.design!;
    expect(design.models).toEqual([part()]);
    expect(design.regions.map((r) => [r.id, r.feature?.key])).toEqual([
      [0, undefined],
      [1, "outline@0"],
      [2, "area@7"],
    ]);
    expect(design.layers?.find((l) => l.model === 1)).toMatchObject({ name: "bracket.step", locked: true });
    expect(host.now().project.steps).toEqual([]);
  });
});

describe("a model's shape whose part is no longer in the drawing", () => {
  // The part is gone; its shapes and layer are left, as a file may hold them.
  const orphaned = () => app((d) => ({ ...d, models: undefined }));

  it("is taken as drawn: an agent may move it and delete it", async () => {
    const host = orphaned();
    expect((await run(host, "shapes_move", { ids: [2], dx: 5, dy: 0 })).shapes[0].x).toBe(45);
    const removed = await run(host, "shapes_remove", { ids: [2] });
    expect(removed.removed).toEqual([2]);
    expect(removed.removedSteps).toEqual(["Pocket"]);
    expect(host.now().project.design!.regions.map((r) => r.id)).toEqual([0, 1]);
  });

  it("is refused while its part is there", async () => {
    expect((await run(app(), "shapes_remove", { ids: [2] })).refused).toMatch(/^Shape 2 is the model's/);
  });
});

describe("how many shapes a part has, as an agent is told", () => {
  it("leaves out the lost ones, which steps keep and nothing cuts", async () => {
    const host = app((d) => ({ ...d, regions: d.regions.map((r) => (r.id === 2 ? { ...r, feature: { ...r.feature!, lost: true } } : r)) }));
    expect((await run(host, "project_get", {})).models[0].shapes).toBe(1);
    expect((await run(host, "model_place", { id: 1, x: 25 })).shapes).toBe(1);
  });
});
