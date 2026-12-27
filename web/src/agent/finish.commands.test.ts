// An agent and a step "Finish to the model": added and set up by commands alone, with a ridge or a stepover, refused in words
// what it cannot take, and told of in project_get, step_settings and what a build answers. The core is the real one, so that the
// project file, the sums and the bar's line are its own.

import { describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

type Wasm = typeof import("../wasm/inlay_wasm");
// `meanwhile`: what happens on the page while the core works out a typed stepover.
const mocks = vi.hoisted(() => ({ wasm: null as null | Wasm, meanwhile: null as null | (() => unknown) }));

vi.mock("../core/client", () => {
  const w = () => mocks.wasm!;
  const json = JSON.stringify;
  const call = async (method: string, ...args: any[]): Promise<any> => {
    switch (method) {
      case "projectToFile":
        return w().projectToFile(json(args[0]));
      case "stepSides":
        return JSON.parse(w().stepSides(json(args[0])));
      case "stepCuts": {
        const said = w().stepCuts(json(args[0]), args[1]);
        return said ? JSON.parse(said) : null;
      }
      case "stepoverForScallop":
        return w().stepoverForScallop(json(args[0]), args[1]) ?? null;
      case "scallopHeight":
        await mocks.meanwhile?.();
        mocks.meanwhile = null;
        return w().scallopHeight(json(args[0]), args[1]) ?? null;
      case "materialHeld":
        return JSON.parse(w().materialHeld(json(args[0])));
      case "jawsOnBar":
        return JSON.parse(w().jawsOnBar(json(args[0])));
      case "modelMapsLacking":
      case "buildPartsLacking":
        return [];
      default:
        throw new Error(`no ${method} in a test`);
    }
  };
  return { core: { call, work: () => Promise.reject(new Error("no work in a test")), cancel: () => undefined } };
});

if (built) {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
}

import type { Design, PlacedModel, Project, Ring, Tool } from "../core/types";
import { newProject } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { CommandError, runCommand, type Command } from "./commands";
import { withFinishing } from "./finish";
import type { Host } from "./host";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "dome.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const tool = (id: string, name: string, kind: string) => ({ id, name, kind, diameter: 3, shankDiameter: 6, flutes: 2, fluteLength: 20, cutting: [row], ...(kind === "v_bit" ? { tipAngle: 60 } : {}) }) as unknown as Tool;
const ball = tool("b", "Ø3 ball", "ball_end");
const flat = tool("f", "Ø3 flat", "flat_end");

/** The part's outline (13), a slope of it (14), a hole (15) and a drawn square (16). */
const design: Design = {
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  regions: [
    { id: 13, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } },
    { id: 14, layer: 1, outer: square(30, 40, 60, 60), holes: [], feature: { model: 1, key: "surface@1,1,6", kind: "surface", floor: 6, top: 12 } },
    { id: 15, layer: 1, outer: square(70, 40, 80, 50), holes: [], feature: { model: 1, key: "area@hole", kind: "area", floor: 0, top: 12, hole: { diameter: 10, end: "through" } } },
    { id: 16, layer: 0, outer: square(120, 40, 140, 60), holes: [] },
  ],
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "dome.step", locked: true, model: 1 }],
  models: [part],
} as unknown as Design;

function app(tools: Tool[] = [ball, flat], change: (project: Project) => Project = (p) => p) {
  const project = change({ ...newProject("Dome"), design, base: { thickness: 18, material: "hardwood" } });
  let state: AppState = { ...initial, ready: true, tools, project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}

async function run(host: Host, name: string, input: Record<string, unknown> = {}): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}
const task = (host: { now(): AppState }) => host.now().project.steps[0].task;
const add = (host: Host, more: Record<string, unknown> = {}, shapeIds = [13]) => run(host, "step_add", { type: "finish", shapeIds, ...more });

describe.skipIf(!built)("an agent adds a finishing step", () => {
  it("with a ridge, on the one ball of the list, and is told the stepover that follows", async () => {
    const host = app();
    const out = await add(host, { task: { ridge: 0.02, along: "y", everything: true } });
    expect(out.refused).toBeUndefined();
    expect(task(host)).toEqual({ type: "finish", along: "y", ridge: 0.02, everything: true, toolId: "b", fromModel: { toModel: {} } });
    expect(out.step).toMatchObject({ type: "finish", ridge: 0.02, stepover: 0.488, timeIsEstimate: true, missing: null });
    expect(out.step.cuts).toHaveLength(1);
  });

  it("with a stepover in place of the ridge, as the panel makes it, and no stepover is written", async () => {
    const host = app();
    const out = await add(host, { task: { stepover: 0.5 } });
    expect(out.refused).toBeUndefined();
    const written = task(host) as unknown as Record<string, unknown>;
    expect(written).not.toHaveProperty("stepover");
    // 1.5 - sqrt(1.5² - 0.25²)
    expect(written.ridge).toBeCloseTo(0.020980057, 8);
    expect(out.step.stepover).toBe(0.5);
  });

  it("on sloped faces, and of the settings left out takes the defaults", async () => {
    const host = app();
    expect((await add(host, {}, [14])).refused).toBeUndefined();
    expect(task(host)).toMatchObject({ along: "x", ridge: 0.01, everything: false });
    // What it is already is no fault.
    expect((await run(app(), "step_add", { type: "finish", task: { fromModel: { toModel: {} } } })).refused).toBeUndefined();
  });

  it("is missing its ball where the list has none or two", async () => {
    for (const tools of [[flat], [ball, { ...ball, id: "b2" }]]) {
      const out = await add(app(tools));
      expect(out.step.missing).toBe("Choose a ball end mill first.");
      expect(out.step).toMatchObject({ ridge: 0.01, timeIsEstimate: true });
      expect(out.step).not.toHaveProperty("stepover");
    }
  });

  it("is refused a stepover that cannot be taken, and nothing is added", async () => {
    const host = app();
    expect((await add(host, { task: { stepover: 0.5, ridge: 0.01 } })).refused).toContain("task.stepover and task.ridge");
    expect((await add(host, { task: { stepover: 3.5 } })).refused).toBe('task.stepover must be a number from 0.11 to 3 mm for "Ø3 ball".');
    expect((await add(host, { task: { stepover: 0.05 } })).refused).toContain("task.stepover");
    expect((await add(app([flat]), { task: { stepover: 0.5 } })).refused).toContain("name it as task.toolId");
    expect(host.now().project.steps).toHaveLength(0);
  });

  it("is refused in words that name the field what the step cannot take", async () => {
    const host = app();
    const refused = async (more: Record<string, unknown>, shapeIds = [13]) => (await add(host, more, shapeIds)).refused as string;
    for (const key of ["depth", "startDepth", "allowance", "leave"]) expect(await refused({ task: { [key]: 1 } }), key).toMatch(new RegExp(`^task\\.${key}: Finishing goes down to the part itself`));
    expect(await refused({ task: { fromModel: { toModel: { allowance: 0.2 } } } })).toMatch(/^task\.fromModel\.toModel\.allowance: Finishing goes/);
    expect(await refused({ task: { fromModel: { toModel: null } } })).toContain("task.fromModel.toModel: a finishing step is always tied");
    expect(await refused({ task: { fromModel: null } })).toContain("task.fromModel: a finishing step is always tied");
    expect(await refused({ task: { fromModel: { starts: { 13: 2 } } } })).toContain("task.fromModel.starts");
    expect(await refused({ task: { fromModel: { margin: 3 } } })).toContain("task.fromModel.margin");
    expect(await refused({ task: { toolId: "f" } })).toBe('task.toolId: "Ø3 flat" is a flat end mill, which leaves steps on a slope: finishing to the model takes a ball end mill.');
    expect(await refused({ task: { toolId: "nope" } })).toContain('no tool "nope"');
    expect(await refused({}, [16])).toBe("shapeIds: Finishing to the model goes over a part's shapes: choose the part's outline, or its sloped or curved faces.");
    expect(await refused({}, [15])).toContain("shapeIds: Shape 15 is neither a part's outline nor a sloped or curved face");
    expect(await refused({ task: { ridge: 2 } })).toBe('task.ridge must be a number from 0.001 to 1.5 mm for "Ø3 ball".');
    expect(await refused({ task: { ridge: 0 } })).toContain("task.ridge");
    expect(await refused({ task: { along: "longer" } })).toBe('task.along must be "x" or "y".');
    expect(await refused({ task: { everything: "yes" } })).toContain("task.everything");
    expect(await refused({ task: { pattern: "raster" } })).toContain("task.pattern is not a setting");
    expect(await refused({ task: { rest: true } })).toContain("task.rest");
    expect(await refused({ levels: { 13: ["a"] } })).toContain("levels are for a pocket");
    expect(host.now().project.steps).toHaveLength(0);
  });
});

describe.skipIf(!built)("an agent changes a finishing step", () => {
  it("sets a stepover against the ball it has, or the one named with it", async () => {
    const host = app();
    const id = (await add(host)).step.id;
    const out = await run(host, "step_update", { id, task: { stepover: 1 } });
    expect(out.step.stepover).toBe(1);
    expect(task(host)).not.toHaveProperty("stepover");
    const wide = { ...ball, id: "w", diameter: 6 };
    const other = app([ball, wide]);
    const added = (await add(other)).step.id;
    expect((await run(other, "step_update", { id: added, task: { toolId: "w", stepover: 4 } })).step).toMatchObject({ stepover: 4 });
    expect(task(other)).toMatchObject({ toolId: "w" });
  });

  it("writes no ridge for a ball or over a ridge that changed while the core worked it out", async () => {
    const wide = { ...ball, id: "w", diameter: 6 };
    const changes: ((t: any) => any)[] = [(t) => ({ ...t, toolId: "w" }), (t) => ({ ...t, ridge: 0.2 })];
    for (const change of changes) {
      const host = app([ball, wide]);
      const id = (await add(host, { task: { toolId: "b" } })).step.id;
      mocks.meanwhile = () => host.apply({ type: "updateStep", id, update: (s) => ({ ...s, task: change(s.task) }) });
      const out = await run(host, "step_update", { id, task: { stepover: 1 } });
      expect(out.refused).toContain("was changed while the ridge was being worked out");
      expect(task(host)).toEqual(change({ ...(task(host) as object), toolId: "b", ridge: 0.01 }));
    }
  });

  it("keeps what is not named, and refuses as step_add does", async () => {
    const host = app();
    const id = (await add(host, { task: { ridge: 0.05, along: "y" } })).step.id;
    await run(host, "step_update", { id, task: { everything: true } });
    expect(task(host)).toMatchObject({ ridge: 0.05, along: "y", everything: true, toolId: "b" });
    for (const input of [{ task: { depth: 2 } }, { task: { toolId: "f" } }, { shapeIds: [16] }, { shapeIds: [13, 15] }, { task: { stepover: 9 } }]) {
      expect((await run(host, "step_update", { id, ...input })).refused, JSON.stringify(input)).toBeTruthy();
    }
    expect((await run(host, "step_update", { id, cutOverrides: { b: { stepover: 0.3 } } })).refused).toContain("cutOverrides.b.stepover: A stepover is typed");
    expect(task(host)).toMatchObject({ ridge: 0.05, along: "y" });
    expect(host.now().project.steps[0].regionIds).toEqual([13]);
  });
});

describe.skipIf(!built)("a finishing step as an agent is told of it", () => {
  it("in project_get, with its ridge, its stepover and that its time is an estimate", async () => {
    const host = app();
    await add(host, { task: { ridge: 0.02 } });
    const got = await run(host, "project_get");
    expect(got.steps[0]).toMatchObject({ type: "finish", ridge: 0.02, stepover: 0.488, timeIsEstimate: true });
    expect(got.steps[0]).not.toHaveProperty("refused");
  });

  it("in step_settings, alone and among all, and no other type's settings are changed", async () => {
    const [alone] = (await run(app(), "step_settings", { type: "finish" })).types;
    expect(alone.what).toBe("Finish to the model");
    expect(Object.keys(alone.settings)).toEqual(["along", "ridge", "stepover", "everything", "toolId", "fromModel"]);
    expect(alone.defaults).toMatchObject({ along: "x", ridge: 0.01, everything: false });
    const all = (await run(app(), "step_settings")).types as { type: string; settings: object; setupUsed: string; optional: string[] }[];
    expect(all.find((t) => t.type === "finish")).toEqual(alone);
    expect(all.find((t) => t.type === "thread")).toMatchObject({ optional: ["fromModel"] });
    expect(all.every((t) => typeof t.setupUsed === "string")).toBe(true);
  });

  it("with the bar's line where the material is on the 4th axis", async () => {
    // The page is 200 mm, more than the axis takes with what the jaws take in: the bar is 180.
    const onAxis = app([ball], (p) => ({ ...p, design: { ...p.design!, width: 180 }, base: { ...p.base, held: "axis" as const } }));
    const out = await add(onAxis);
    expect(out.refused).toBeUndefined();
    expect(out.step.refused).toEqual(["Waits: a bar on the 4th axis is not finished with a ball yet."]);
    expect((await run(onAxis, "project_get")).steps[0].refused).toEqual(out.step.refused);
  });
});

describe.skipIf(!built)("what a build answers of a finishing step", () => {
  const stub = (name: string, answer: unknown): Command => ({ name, title: name, description: "", inputSchema: { type: "object" }, run: async () => answer });
  const refuse = (code: "invalid_input" | "not_found", text: string) => new CommandError(code, text);

  it("says the ridge and the stepover, and that the time of its files is an estimate", async () => {
    const host = app();
    const id = (await add(host, { task: { ridge: 0.02 } })).step.id;
    const [build, list, exported] = withFinishing(
      [
        stub("step_build", { step: { id, name: "Finish 1" }, parts: { "Finish 1": { minutes: 3 } } }),
        stub("timeline_build", { steps: [{ stepId: id }, { stepId: "other" }], files: [{ file: 1 }] }),
        stub("gcode_export", { made: [{ steps: ["Finish 1"] }, { steps: ["Pocket 1"] }] }),
      ],
      refuse,
    );
    expect(await build.run({ id }, host)).toMatchObject({ step: { ridge: 0.02, stepover: 0.488, timeIsEstimate: true }, parts: { "Finish 1": { minutes: 3, timeIsEstimate: true } } });
    const worked = { ...host.state(), timeline: { result: { files: [{ stepIds: [id] }] } } } as unknown as AppState;
    const out = (await list.run({}, { ...host, state: () => worked })) as Record<string, any>;
    expect(out.steps[0]).toMatchObject({ ridge: 0.02, timeIsEstimate: true });
    expect(out.steps[1]).toEqual({ stepId: "other" });
    expect(out.files[0].timeIsEstimate).toBe(true);
    const { made } = (await exported.run({}, host)) as Record<string, any>;
    expect(made[0].timeIsEstimate).toBe(true);
    expect(made[1]).not.toHaveProperty("timeIsEstimate");
  });
});
