// An agent's commands for the levels of a part that a pocket on its outline
// clears, run against the app's own reducer, with a core that answers what a
// step cuts and nothing else.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({
  core: {
    work: () => Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string) => {
      if (method === "modelMapsLacking" || method === "buildPartsLacking") return Promise.resolve([]);
      if (method !== "stepCuts") return Promise.reject(new Error("no core in a test"));
      return Promise.resolve({ cuts: [{ shape: 13, start: 0, depth: 11, through: false, side: "inside" }] });
    },
  },
}));

import type { Design, Feature, FlatArea, PlacedModel, Project, Ring, Step, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const parts: PlacedModel[] = [
  { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] },
  { id: 2, fingerprint: "b".repeat(64), name: "old.step", up: "+z", at: [120, 30], size: [40, 40, 12] },
];
const feature = (model: number, key: string, extra: Partial<Feature> = {}): Feature => ({ model, key, kind: "area", floor: 7, ...extra });
const endMill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, cutting: [] } as unknown as Tool;

/** The levels of the bracket's outline: its top, open to the side, a pocket below it, and a floor right through. */
const AREAS: FlatArea[] = [
  { key: "area@top", outer: square(20, 30, 100, 90), floor: 12, open: true },
  { key: "area@pocket", outer: square(40, 40, 60, 60), top: 12, floor: 7 },
  { key: "area@way", outer: square(70, 40, 80, 50), top: 12, floor: 0 },
];

/**
 * A stock 18 mm thick with a drawn square (0), the bracket's pocket (11) and outline (13), and an outline (23) of a part kept before
 * version 10, whose areas have no keys yet.
 */
function app(steps: Step[] = []): Host & { now(): AppState } {
  const design: Design = {
    sourceName: "",
    width: 200,
    height: 150,
    scale: 1,
    mirror: false,
    regions: [
      { id: 0, outer: square(150, 100, 190, 140), holes: [] },
      { id: 11, layer: 1, outer: square(40, 40, 60, 60), holes: [], feature: feature(1, "area@pocket", { top: 12 }) },
      { id: 13, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: feature(1, "outline@0", { kind: "outline", floor: 0, areas: AREAS }) },
      {
        id: 23,
        layer: 2,
        outer: square(120, 30, 160, 70),
        holes: [],
        feature: feature(2, "outline@0", { kind: "outline", floor: 0, areas: [{ outer: square(120, 30, 160, 70), floor: 12 }, { outer: square(130, 40, 140, 50), top: 12, floor: 6 }] }),
      },
    ],
    layers: [
      { id: 0, name: "Layer 1" },
      { id: 1, name: "bracket.step", locked: true, model: 1 },
      { id: 2, name: "old.step", locked: true, model: 2 },
    ],
    models: parts,
  };
  const project = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 }, steps } as Project;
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

/** The levels the step keeps in the project, as the file has them. */
const keptLevels = (host: { now(): AppState }, id: string) => {
  const task = host.now().project.steps.find((step) => step.id === id)!.task;
  return task.type === "pocket" ? task.fromModel?.levels : undefined;
};

describe("an agent told of a part's levels", () => {
  it("is told each level of an outline, the highest first, with its key, heights, side and words", async () => {
    const shapes = (await run(app(), "project_get", {})).shapes as Record<string, any>[];
    const outline = shapes.find((s) => s.id === 13)!;
    expect(outline.levels).toEqual([
      { key: "area@top", from: 0, to: 6, open: true, label: "Level 6 mm down, open to the side" },
      { key: "area@pocket", from: 6, to: 11, open: false, label: "Level 11 mm down" },
      { key: "area@way", from: 6, to: "through", open: false, label: "Level right through" },
    ]);
    // Not of other shapes, and of an outline without keys yet, why not.
    expect(shapes.find((s) => s.id === 11)!.levels).toBeUndefined();
    expect(shapes.find((s) => s.id === 23)!.levels).toBeUndefined();
    expect(shapes.find((s) => s.id === 23)!.levelsNote).toMatch(/STEP file is read again/);
  });
});

describe("an agent picking levels for a pocket", () => {
  it("adds a pocket that clears some of a part's levels, said beside its settings", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [13], levels: { 13: ["area@pocket"] } });
    expect(added.refused).toBeUndefined();
    expect(added.step.levels).toEqual({ "13": ["area@pocket"] });
    expect(added.step.task.fromModel.levels).toBeUndefined();
    expect(keptLevels(host, added.step.id)).toEqual({ "13": ["area@pocket"] });
  });

  it("keeps no entry for all the levels, or for none", async () => {
    for (const keys of [[], ["area@top", "area@pocket", "area@way"]]) {
      const host = app();
      const added = await run(host, "step_add", { type: "pocket", shapeIds: [13], levels: { 13: keys } });
      expect(added.step.levels).toBeUndefined();
      expect(keptLevels(host, added.step.id)).toBeUndefined();
    }
  });

  it("sets, changes and clears them with step_update", async () => {
    const host = app();
    const { step } = await run(host, "step_add", { type: "pocket", shapeIds: [13] });
    expect(step.levels).toBeUndefined();
    await run(host, "step_update", { id: step.id, levels: { 13: ["area@top"] } });
    expect(keptLevels(host, step.id)).toEqual({ "13": ["area@top"] });
    await run(host, "step_update", { id: step.id, levels: { 13: ["area@top", "area@way", "area@top"] } });
    expect(keptLevels(host, step.id)).toEqual({ "13": ["area@top", "area@way"] });
    // A change to other settings leaves them be.
    await run(host, "step_update", { id: step.id, task: { fromModel: { margin: 2 } } });
    expect(keptLevels(host, step.id)).toEqual({ "13": ["area@top", "area@way"] });
    await run(host, "step_update", { id: step.id, levels: null });
    expect(keptLevels(host, step.id)).toBeUndefined();
  });

  it("drops the levels of an outline taken out of the step", async () => {
    const host = app();
    const { step } = await run(host, "step_add", { type: "pocket", shapeIds: [13], levels: { 13: ["area@top"] } });
    await run(host, "step_update", { id: step.id, shapeIds: [11] });
    expect(keptLevels(host, step.id)).toBeUndefined();
  });

  it("refuses what is no level of a pocket's outline, saying what to do instead", async () => {
    const host = app();
    const refused = async (input: Record<string, unknown>) => (await run(host, "step_add", input)).refused;
    expect(await refused({ type: "pocket", shapeIds: [13], levels: { 13: ["area@nowhere"] } })).toBe(
      'Shape 13 has no level "area@nowhere". Its levels: "area@top", "area@pocket", "area@way".',
    );
    expect(await refused({ type: "pocket", shapeIds: [11], levels: { 11: ["area@pocket"] } })).toBe(
      "Shape 11 is not a part's outline: levels are picked on the outline, shape 13, by the keys project_get lists under it.",
    );
    expect(await refused({ type: "pocket", shapeIds: [0], levels: { 0: ["area@top"] } })).toBe(
      "Shape 0 is not a part's outline: levels are picked on a part's outline only.",
    );
    expect(await refused({ type: "contour", shapeIds: [13], levels: { 13: ["area@top"] } })).toBe(
      "levels are for a pocket on a part's outline: a contour takes each shape whole. Leave levels out.",
    );
    expect(await refused({ type: "pocket", shapeIds: [11], levels: { 13: ["area@top"] } })).toBe("Shape 13 is not among the step's shapes: name it in shapeIds too.");
    expect(await refused({ type: "pocket", shapeIds: [23], levels: { 23: ["x"] } })).toMatch(/^Shape 23's levels cannot be picked until the part's STEP file is read again/);
    expect(await refused({ type: "pocket", shapeIds: [13], levels: { 99: ["x"] } })).toMatch(/^levels names shape 99/);
    expect(await refused({ type: "pocket", shapeIds: [13], task: { fromModel: { levels: { 13: ["area@top"] } } } })).toBe(
      "A pocket's levels are not a setting of task.fromModel: give them as levels, beside shapeIds.",
    );
    // Not an object of lists.
    for (const levels of [["area@top"], "area@top", 13]) {
      expect(await refused({ type: "pocket", shapeIds: [13], levels })).toBe("input.levels must be an object");
    }
    expect(await refused({ type: "pocket", shapeIds: [13], levels: { 13: "area@top" } })).toBe("levels.13 must be a list of level keys.");
    // As many keys as the outline has levels, one of them unknown: unknown, not all of them.
    expect(await refused({ type: "pocket", shapeIds: [13], levels: { 13: ["area@top", "area@pocket", "area@nowhere"] } })).toBe(
      'Shape 13 has no level "area@nowhere". Its levels: "area@top", "area@pocket", "area@way".',
    );
    // Nothing was added.
    expect(host.now().project.steps).toEqual([]);
  });

  it("says a level the part's new file has not in what the step still lacks", async () => {
    const lost = {
      id: "p",
      name: "Pocket 1",
      regionIds: [13],
      task: { type: "pocket", startDepth: 0, depth: 3, pattern: "offset", clearingToolIds: ["m"], fromModel: { levels: { 13: ["area@pocket", "area@gone"] } } },
    } as unknown as Step;
    const steps = (await run(app([lost]), "project_get", {})).steps as Record<string, any>[];
    expect(steps[0].levels).toEqual({ "13": ["area@pocket", "area@gone"] });
    expect(steps[0].missing).toBe("1 of the levels picked on shape 13, the part's outline, is not in the part's new STEP file: take it out, or choose another.");
  });
});
