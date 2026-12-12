// An agent and a pocket that clears down to the part (`fromModel.toModel`, version 19): told of it, it keeps it as it changes the
// step's other settings, and it is refused in words when it names it, until clearing down to the part is made.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({
  core: {
    work: () => Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string) => {
      if (method === "modelMapsLacking" || method === "buildPartsLacking") return Promise.resolve([]);
      if (method !== "stepCuts") return Promise.reject(new Error("no core in a test"));
      return Promise.resolve({ cuts: [{ shape: 13, start: 2, depth: 12, through: false, side: "inside" }] });
    },
  },
}));

import type { Design, FlatArea, PlacedModel, Project, Ring, Step, Tool } from "../core/types";
import { newProject, newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { tieOf, withTie } from "../model/tie";
import { runCommand } from "./commands";
import type { Host } from "./host";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const endMill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, cutting: [] } as unknown as Tool;
const AREAS: FlatArea[] = [
  { key: "area@top", outer: square(20, 30, 100, 90), floor: 12, open: true },
  { key: "area@pocket", outer: square(40, 40, 60, 60), top: 12, floor: 7 },
];
const TO_MODEL = { allowance: 0.3, start: 2, deepest: 12 };

/** A stock 18 mm thick with the bracket's outline (13), and a pocket on it that clears down to the part. */
function app(): Host & { now(): AppState } {
  const design: Design = {
    sourceName: "",
    width: 200,
    height: 150,
    scale: 1,
    mirror: false,
    regions: [{ id: 13, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: AREAS } }],
    layers: [
      { id: 0, name: "Layer 1" },
      { id: 1, name: "bracket.step", locked: true, model: 1 },
    ],
    models: [part],
  };
  const blank = newStep("pocket", [13], [], newProject("x").setup);
  const pocket = withTie({ ...blank, id: "down", task: { ...blank.task, clearingToolIds: ["m"] } as Step["task"] }, { toModel: TO_MODEL });
  const project = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 }, steps: [pocket] } as Project;
  let state: AppState = { ...initial, ready: true, tools: [endMill], project };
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

const kept = (host: { now(): AppState }) => tieOf(host.now().project.steps[0])?.toModel;

describe("an agent and a pocket that clears down to the part", () => {
  it("is told of it with the step's settings", async () => {
    const got = await run(app(), "project_get", {});
    expect(got.refused).toBeUndefined();
    const step = (got.steps as Record<string, any>[]).find((s) => s.id === "down")!;
    expect(step.task.fromModel.toModel).toEqual(TO_MODEL);
  });

  it("keeps it as the step's other settings change", async () => {
    const host = app();
    const updated = await run(host, "step_update", { id: "down", task: { fromModel: { margin: 3 } } });
    expect(updated.refused).toBeUndefined();
    expect(tieOf(host.now().project.steps[0])?.margin).toBe(3);
    expect(kept(host)).toEqual(TO_MODEL);
    await run(host, "step_update", { id: "down", name: "Down", task: { rest: true } });
    expect(kept(host)).toEqual(TO_MODEL);
  });

  it("is refused in words when it names it, and nothing changes", async () => {
    for (const toModel of [{ allowance: 1 }, {}]) {
      const host = app();
      const updated = await run(host, "step_update", { id: "down", task: { fromModel: { toModel, margin: 3 } } });
      expect(updated.refused).toBe("task.fromModel.toModel, clearing a pocket down to the part, is not made yet: leave it out, or give null to take it away.");
      expect(kept(host)).toEqual(TO_MODEL);
      expect(tieOf(host.now().project.steps[0])?.margin).toBeUndefined();
    }
    // null takes it away: the pocket clears its flat levels again.
    const cleared = app();
    const taken = await run(cleared, "step_update", { id: "down", task: { fromModel: { toModel: null } } });
    expect(taken.refused).toBeUndefined();
    expect(kept(cleared)).toBeUndefined();
    expect(tieOf(cleared.now().project.steps[0])).toEqual({});
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [13], task: { fromModel: { toModel: {} } } });
    expect(added.refused).toBe("task.fromModel.toModel, clearing a pocket down to the part, is not made yet: leave it out, or give null to take it away.");
    expect(host.now().project.steps).toHaveLength(1);
  });
});
