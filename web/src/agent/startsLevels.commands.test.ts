// An agent's commands for the start typed for a shape and the start and end typed for a level, run against the app's own reducer,
// with a core that answers what a step cuts and nothing else.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({
  core: {
    work: () => Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string) => {
      if (method === "modelMapsLacking" || method === "buildPartsLacking") return Promise.resolve([]);
      if (method !== "stepCuts") return Promise.reject(new Error("no core in a test"));
      return Promise.resolve({
        cuts: [
          { shape: 11, start: 2, depth: 11, through: false, side: "inside", end: 11, part: { start: 6, depth: 11, through: false }, partEnd: 11 },
          {
            shape: 13,
            start: 0,
            depth: 11,
            through: false,
            side: "inside",
            levels: [
              { key: "area@top", letter: "A", start: 0, depth: 6, through: false, recorded: [0, 6] },
              { key: "area@pocket", letter: "B", start: 7, depth: 11, through: false, recorded: [7, 11], part: { start: 6, depth: 11, through: false } },
            ],
          },
        ],
      });
    },
  },
}));

import type { Design, Feature, FlatArea, PlacedModel, Project, Ring, Step, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { withTie } from "../model/tie";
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

/** The tie of a pocket as the project holds it. */
const typed = (host: { now(): AppState }, id: string) => {
  const task = host.now().project.steps.find((step) => step.id === id)!.task;
  return task.type === "pocket" ? task.fromModel : undefined;
};

describe("an agent typing starts and the ends of levels", () => {
  it("types a start for a shape, to the thousandth, merged over those there, and takes one away with null", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [11], task: { fromModel: { starts: { "11": 2.0004 } } } });
    expect(added.refused).toBeUndefined();
    expect(typed(host, added.step.id)).toEqual({ starts: { "11": 2 } });
    const more = await run(host, "step_update", { id: added.step.id, shapeIds: [11, 13], task: { fromModel: { starts: { "13": 1 } } } });
    expect(more.refused).toMatch(/is the part's outline/);
    const other = await run(host, "step_update", { id: added.step.id, task: { fromModel: { depths: { "11": 9 }, starts: { "11": 3 } } } });
    expect(typed(host, other.step.id)).toEqual({ depths: { "11": 9 }, starts: { "11": 3 } });
    expect(typed(host, other.step.id)?.starts).toEqual({ "11": 3 });
    const gone = await run(host, "step_update", { id: added.step.id, task: { fromModel: { starts: { "11": null } } } });
    expect(typed(host, gone.step.id)).toEqual({ depths: { "11": 9 } });
    await run(host, "step_update", { id: added.step.id, task: { fromModel: { starts: { "11": 4 } } } });
    expect(typed(host, added.step.id)?.starts).toEqual({ "11": 4 });
    await run(host, "step_update", { id: added.step.id, task: { fromModel: { starts: null } } });
    expect(typed(host, added.step.id)?.starts).toBeUndefined();
  });

  it("refuses a start that is not a number, is below 0, or reaches the stock's thickness, or is for a chamfer", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [11] });
    const start = (starts: unknown) => run(host, "step_update", { id: added.step.id, task: { fromModel: { starts } } });
    expect((await start({ "11": -1 })).refused).toMatch(/must be a start in mm, 0 or more/);
    expect((await start({ "11": "2" })).refused).toMatch(/must be a start in mm/);
    expect((await start({ "11": 18 })).refused).toMatch(/must be a number from 0 to under 18 mm/);
    expect((await start({ "__proto__": 2 })).refused ?? "").toBe("");
    expect((await start([1])).refused).toMatch(/must be an object of starts/);
    const chamfer = await run(host, "step_add", { type: "chamfer", shapeIds: [11] });
    expect((await run(host, "step_update", { id: chamfer.step.id, task: { fromModel: { starts: { "11": 1 } } } })).refused).toMatch(/starts is for a pocket, a contour, a drilling or a thread/);
  });

  it("types the start and the end of a level by outline and key, merged, with null for one end, a level or an outline", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [13], task: { fromModel: { levelCuts: { "13": { "area@pocket": { start: 7.0004, depth: 10 } } } } } });
    expect(added.refused).toBeUndefined();
    expect(typed(host, added.step.id)?.levelCuts).toEqual({ "13": { "area@pocket": { start: 7, depth: 10 } } });
    const upd = (levelCuts: unknown) => run(host, "step_update", { id: added.step.id, task: { fromModel: { levelCuts } } });
    await upd({ "13": { "area@top": { depth: 5 } } });
    expect(typed(host, added.step.id)?.levelCuts).toEqual({ "13": { "area@pocket": { start: 7, depth: 10 }, "area@top": { depth: 5 } } });
    await upd({ "13": { "area@pocket": { start: null } } });
    expect(typed(host, added.step.id)?.levelCuts?.["13"]?.["area@pocket"]).toEqual({ depth: 10 });
    await upd({ "13": { "area@pocket": null } });
    expect(Object.keys(typed(host, added.step.id)?.levelCuts?.["13"] ?? {})).toEqual(["area@top"]);
    await upd({ "13": { "area@top": { depth: null } } });
    expect(typed(host, added.step.id)?.levelCuts).toBeUndefined();
    await upd({ "13": { "area@top": { depth: 5 } } });
    await upd({ "13": null });
    expect(typed(host, added.step.id)?.levelCuts).toBeUndefined();
    await upd({ "13": { "area@top": { depth: 5 } } });
    await upd(null);
    expect(typed(host, added.step.id)?.levelCuts).toBeUndefined();
  });

  it("refuses a level that is not the outline's, a number out of range, a stray key, and any step but a pocket", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [13] });
    const upd = (levelCuts: unknown) => run(host, "step_update", { id: added.step.id, task: { fromModel: { levelCuts } } });
    expect((await upd({ "13": { gone: { depth: 5 } } })).refused).toMatch(/^Shape 13 has no level "gone"/);
    expect((await upd({ "13": { "area@top": { depth: 21 } } })).refused).toMatch(/must be a number more than 0 and at most 20 mm/);
    expect((await upd({ "13": { "area@top": { depth: 0 } } })).refused).toMatch(/must be a number in mm \(more than 0\)/);
    expect((await upd({ "13": { "area@top": { start: 18 } } })).refused).toMatch(/under 18 mm/);
    expect((await upd({ "13": { "area@top": { from: 1 } } })).refused).toMatch(/is not one of start and depth/);
    expect((await upd({ "13": { "area@top": {} } })).refused ?? "").toBe("");
    expect((await upd({ "11": { "area@top": { depth: 5 } } })).refused).toMatch(/^Shape 11 is not among the step's shapes/);
    const contour = await run(host, "step_add", { type: "contour", shapeIds: [11] });
    expect((await run(host, "step_update", { id: contour.step.id, task: { fromModel: { levelCuts: { "13": { "area@top": { depth: 5 } } } } } })).refused).toMatch(/levelCuts is for a pocket/);
  });

  it("refuses a leave, saying what to type in its place, and takes an old one away with null", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [11] });
    const refused = (await run(host, "step_update", { id: added.step.id, task: { fromModel: { leave: 0.5 } } })).refused as string;
    expect(refused).toMatch(/leave is gone/);
    expect(refused).toMatch(/depths/);
    expect(refused).toMatch(/levelCuts/);
    expect((await run(host, "step_update", { id: added.step.id, task: { fromModel: { leave: null } } })).refused).toBeUndefined();
  });

  it("takes what was typed for a level out of the step with the level, as the page does", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [13], levels: { 13: ["area@top", "area@pocket"] }, task: { fromModel: { levelCuts: { "13": { "area@top": { depth: 5 }, "area@pocket": { depth: 10 } } } } } });
    expect(added.refused).toBeUndefined();
    await run(host, "step_update", { id: added.step.id, levels: { 13: ["area@pocket", "area@way"] } });
    expect(typed(host, added.step.id)?.levelCuts).toEqual({ "13": { "area@pocket": { depth: 10 } } });
  });

  it("drops what a new file left typed for levels it no longer has, and judges only the keys a patch names", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [13] });
    // A key from an older file, as a part's new STEP file leaves it.
    await host.apply({ type: "updateStep", id: added.step.id, update: (j) => withTie(j, { levelCuts: { "13": { "area@gone": { depth: 5 }, "area@pocket": { depth: 9 } } } }) });
    const patched = await run(host, "step_update", { id: added.step.id, task: { fromModel: { levelCuts: { "13": { "area@top": { depth: 4 } } } } } });
    expect(patched.refused).toBeUndefined();
    expect(typed(host, added.step.id)?.levelCuts).toEqual({ "13": { "area@pocket": { depth: 9 }, "area@top": { depth: 4 } } });
    // A key the patch names that the outline has not is still refused.
    expect((await run(host, "step_update", { id: added.step.id, task: { fromModel: { levelCuts: { "13": { "area@nowhere": { depth: 4 } } } } } })).refused).toMatch(/has no level "area@nowhere"/);
  });

  it("tells, in project_get, each level a pocket clears, with its letter and the part's own where one is typed", async () => {
    const host = app();
    const added = await run(host, "step_add", { type: "pocket", shapeIds: [11, 13] });
    await run(host, "step_update", { id: added.step.id, task: { fromModel: { starts: { "11": 2 }, levelCuts: { "13": { "area@pocket": { start: 7 } } } } } });
    const step = ((await run(host, "project_get", {})).steps as Record<string, any>[]).find((s) => s.id === added.step.id)!;
    const [slot, outline] = step.cuts;
    expect(slot).toMatchObject({ shape: 11, from: 2, startTyped: true, partFrom: 6 });
    expect(slot.typed).toBeUndefined();
    expect(outline.levels).toEqual([
      { key: "area@top", letter: "A", from: 0, to: 6 },
      { key: "area@pocket", letter: "B", from: 7, to: 11, startTyped: true, partFrom: 6 },
    ]);
  });
});
