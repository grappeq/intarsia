// An agent and a pocket that clears down to the part (`fromModel.toModel`, version 18): told of it, it keeps it as it changes the
// step's other settings, sets it, changes its numbers, takes it away, and is refused in words where it cannot.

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
    regions: [{ id: 13, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: AREAS } }, { id: 14, layer: 1, outer: square(40, 70, 45, 75), holes: [], feature: { model: 1, key: "area@hole", kind: "area", floor: 0, top: 12 } }],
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
    await run(host, "step_update", { id: "down", name: "Down", task: { margin: 3 } });
    expect(kept(host)).toEqual(TO_MODEL);
  });

  it("takes the pair of it and only what is left, either way, and refuses a start past the file's limit", async () => {
    const host = app();
    const rest = await run(host, "step_update", { id: "down", task: { rest: true } });
    expect(rest.refused).toBeUndefined();
    expect(host.now().project.steps[0].task).toHaveProperty("rest", true);
    expect(tieOf(host.now().project.steps[0])?.toModel).toBeDefined();
    const plain = app();
    await run(plain, "step_update", { id: "down", task: { fromModel: { toModel: null } } });
    await run(plain, "step_update", { id: "down", task: { rest: true } });
    const on = await run(plain, "step_update", { id: "down", task: { fromModel: { toModel: {} } } });
    expect(on.refused).toBeUndefined();
    expect(plain.now().project.steps[0].task).toHaveProperty("rest", true);
    const added = await run(app(), "step_add", { type: "pocket", shapeIds: [13], task: { clearingToolIds: ["m"], rest: true, fromModel: { toModel: {} } } });
    expect(added.refused).toBeUndefined();
    const far = await run(app(), "step_update", { id: "down", task: { fromModel: { toModel: { start: 200000 } } } });
    expect(far.refused).toContain("0 to 100000");
  });

  it("refuses shapes that are no outlines for a step that has it", async () => {
    const host = app();
    const got = await run(host, "step_update", { id: "down", shapeIds: [13, 14] });
    expect(got.refused).toContain("part's outline or on its slopes");
    expect(host.now().project.steps[0].regionIds).not.toContain(14);
  });

  it("sets it on a pocket added on the part's outline, and on one updated", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [13], task: { clearingToolIds: ["m"], fromModel: { toModel: {} } } });
    expect(added.refused).toBeUndefined();
    expect(tieOf(host.now().project.steps[1])?.toModel).toEqual({});
    const plain = app();
    await run(plain, "step_update", { id: "down", task: { fromModel: { toModel: null } } });
    const on = await run(plain, "step_update", { id: "down", task: { fromModel: { toModel: { allowance: 0.5, start: 1, deepest: 9 } } } });
    expect(on.refused).toBeUndefined();
    expect(kept(plain)).toEqual({ allowance: 0.5, start: 1, deepest: 9 });
  });

  it("changes one number at a time and leaves the others", async () => {
    const host = app();
    await run(host, "step_update", { id: "down", task: { fromModel: { toModel: { allowance: 1 } } } });
    expect(kept(host)).toEqual({ allowance: 1, start: 2, deepest: 12 });
    await run(host, "step_update", { id: "down", task: { fromModel: { toModel: { start: 4 } } } });
    expect(kept(host)).toEqual({ allowance: 1, start: 4, deepest: 12 });
    await run(host, "step_update", { id: "down", task: { fromModel: { toModel: { deepest: 20 } } } });
    expect(kept(host)).toEqual({ allowance: 1, start: 4, deepest: 20 });
    // 0 is none: it is left out of the file.
    await run(host, "step_update", { id: "down", task: { fromModel: { toModel: { allowance: 0, start: 0 } } } });
    expect(kept(host)).toEqual({ deepest: 20 });
    // start and deepest together are judged as they will stand.
    const both = await run(host, "step_update", { id: "down", task: { fromModel: { toModel: { start: 15, deepest: 18 } } } });
    expect(both.refused).toBeUndefined();
    expect(kept(host)).toEqual({ start: 15, deepest: 18 });
  });

  it("takes deepest away with null, and all of it with null or false; {} leaves the numbers as they are", async () => {
    const host = app();
    await run(host, "step_update", { id: "down", task: { fromModel: { toModel: { deepest: null } } } });
    expect(kept(host)).toEqual({ allowance: 0.3, start: 2 });
    await run(host, "step_update", { id: "down", task: { fromModel: { toModel: {} } } });
    expect(kept(host)).toEqual({ allowance: 0.3, start: 2 });
    for (const gone of [null, false]) {
      const h = app();
      const taken = await run(h, "step_update", { id: "down", task: { fromModel: { toModel: gone } } });
      expect(taken.refused).toBeUndefined();
      expect(kept(h)).toBeUndefined();
      expect(tieOf(h.now().project.steps[0])).toEqual({});
    }
  });

  it("is refused in words where it cannot be, and nothing changes", async () => {
    const refused = async (toModel: unknown, words: string) => {
      const host = app();
      const got = await run(host, "step_update", { id: "down", task: { fromModel: { toModel, margin: 3 } } });
      expect(got.refused).toBe(words);
      expect(kept(host)).toEqual(TO_MODEL);
      expect(tieOf(host.now().project.steps[0])?.margin).toBeUndefined();
    };
    await refused({ allowance: 11 }, "task.fromModel.toModel.allowance must be a number of mm from 0 to 10, or null.");
    await refused({ allowance: -1 }, "task.fromModel.toModel.allowance must be a number of mm from 0 to 10, or null.");
    await refused({ start: "2" }, "task.fromModel.toModel.start must be a number of mm from 0 to 100000, or null.");
    await refused({ start: -1 }, "task.fromModel.toModel.start must be a number of mm from 0 to 100000, or null.");
    await refused({ deepest: 0 }, "task.fromModel.toModel.deepest must be a number of mm, more than 0 and at most 100000, or null for as deep as the part goes.");
    await refused({ deepest: 1 }, 'Down to the part: "No deeper than" must be more than "Start at" (2 mm).');
    await refused({ start: 12 }, 'Down to the part: "No deeper than" must be more than "Start at" (12 mm).');
    await refused({ depth: 3 }, "task.fromModel.toModel.depth is not a setting: it has allowance, start and deepest.");
    await refused(true, "task.fromModel.toModel must be an object, { allowance, start, deepest }, {} for the defaults, or null to take it away.");
    await refused([], "task.fromModel.toModel must be an object, { allowance, start, deepest }, {} for the defaults, or null to take it away.");
  });

  it("is refused on a step that is not a pocket, or has a shape that is not a part's outline", async () => {
    const host = app();
    const contour = await run(host, "step_add", { type: "contour", shapeIds: [13], task: { fromModel: { toModel: {} } } });
    expect(contour.refused).toBe("task.fromModel.toModel is for a pocket: only a pocket clears down to the part.");
    expect(host.now().project.steps).toHaveLength(1);
    // null on a contour is no refusal: it is taken away, and there was none.
    const none = await run(host, "step_add", { type: "contour", shapeIds: [13], task: { fromModel: { toModel: null } } });
    expect(none.refused).toBeUndefined();
    // A pocket on a flat area of the part, not its outline.
    const withArea = app();
    withArea.now().project.design!.regions.push({
      id: 14,
      layer: 1,
      outer: square(40, 40, 60, 60),
      holes: [],
      feature: { model: 1, key: "area@pocket", kind: "area", floor: 7, areas: AREAS },
    } as unknown as Design["regions"][number]);
    const area = await run(withArea, "step_add", { type: "pocket", shapeIds: [14], task: { clearingToolIds: ["m"], fromModel: { toModel: {} } } });
    expect(area.refused).toBe("task.fromModel.toModel is for a pocket on a part's outline or on its slopes (shapes of kind surface) only: every shape of the step must be one of them.");
    expect(withArea.now().project.steps).toHaveLength(1);
  });

  it("says what is wrong in the step's missing line", async () => {
    const host = app();
    const step = (await run(host, "project_get", {})).steps.find((s: any) => s.id === "down");
    expect(step.missing === null || typeof step.missing === "string").toBe(true);
    // A deepest not more than the start, as a file may hold it, is told in missing.
    const bad = app();
    bad.now().project.steps[0] = withTie(bad.now().project.steps[0], { toModel: { start: 5, deepest: 3 } });
    const got = (await run(bad, "project_get", {})).steps.find((s: any) => s.id === "down");
    expect(got.missing).toContain("No deeper than");
  });
  it("takes a part's slopes, shapes of kind surface, in place of the outline, and with the outline too", async () => {
    const host = app();
    host.now().project.design!.regions.push({
      id: 15,
      layer: 1,
      outer: square(40, 40, 60, 60),
      holes: [],
      feature: { model: 1, key: "surface@50,50,9", kind: "surface", top: 12, floor: 7 },
    } as unknown as Design["regions"][number]);
    const slope = await run(host, "step_add", { type: "pocket", shapeIds: [15], task: { clearingToolIds: ["m"], fromModel: { toModel: {} } } });
    expect(slope.refused).toBeUndefined();
    expect(host.now().project.steps).toHaveLength(2);
    const both = await run(host, "step_update", { id: "down", shapeIds: [13, 15] });
    expect(both.refused).toBeUndefined();
    expect(host.now().project.steps[0].regionIds).toEqual([13, 15]);
    // Another step does not take it: the core says so in words; the agent does not set toModel on it.
    const contour = await run(host, "step_add", { type: "contour", shapeIds: [15], task: { fromModel: { toModel: {} } } });
    expect(contour.refused).toBe("task.fromModel.toModel is for a pocket: only a pocket clears down to the part.");
  });
});
