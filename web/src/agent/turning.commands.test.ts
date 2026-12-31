// An agent adds, reads and changes a lathe profile and a parting off by the commands of every other step, and is given the file
// of either by the export. The core is the real one behind the worker the page runs; the reader and the browser's store are made up.

import { beforeEach, describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

const mocks = vi.hoisted(() => ({ part: null as unknown }));

// The page's own worker, run here: each call is posted to it and its answer awaited.
const worker = vi.hoisted(() => ({ self: { onmessage: null as null | ((e: unknown) => Promise<void>), postMessage: (_: unknown) => undefined as void } }));
vi.mock("../core/client", () => {
  let id = 0;
  const call = async (method: string, ...args: unknown[]): Promise<unknown> => {
    await import("../core/worker");
    let answer: { ok: boolean; value?: unknown; error?: string } | undefined;
    worker.self.postMessage = (message) => {
      if (message && typeof message === "object" && "ok" in message) answer = message as typeof answer;
    };
    await worker.self.onmessage!({ data: { id: ++id, method, args } });
    if (!answer!.ok) throw new Error(answer!.error);
    return answer!.value;
  };
  return { core: { call, work: (_tag: string, _progress: unknown, method: string, ...args: unknown[]) => call(method, ...args), cancel: () => undefined } };
});

vi.mock("../model/parts", async (original) => ({ ...(await original<typeof import("../model/parts")>()), createParts: () => async () => mocks.part }));
vi.mock("../storage/db", async (original) => ({ ...(await original<typeof import("../storage/db")>()), hasModel: async () => false, putModel: async () => undefined, getPart: async () => undefined, putPart: async () => undefined }));

if (built) {
  vi.stubGlobal("self", worker.self);
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
}

import type { Tool } from "../core/types";
import { NEEDS_THE_AXIS } from "../model/turningNew";
import { NECK_GONE } from "../state/barWords";
import { DEFAULT_MACHINE, DEFAULT_SETUP } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import { bindHost, type Host } from "./host";

// A peg round about the bar's axis: a short cylinder and 14 across, lying along X.
const [ROUND, LONG] = [96, 8];
const rim = (x: number, i: number) => [x, 7 + 7 * Math.cos((2 * Math.PI * i) / ROUND), 7 + 7 * Math.sin((2 * Math.PI * i) / ROUND)];
const peg = Array.from({ length: ROUND }, (_, i) => [
  [rim(0, i), rim(LONG, i), rim(LONG, i + 1)],
  [rim(0, i), rim(LONG, i + 1), rim(0, i + 1)],
  [[0, 7, 7], rim(0, i + 1), rim(0, i)],
  [[LONG, 7, 7], rim(LONG, i), rim(LONG, i + 1)],
]).flat(2);
mocks.part = { triangles: new Float32Array(peg.flat()), size: [LONG, 14, 14], bodies: 1, kinds: {} };

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 2 };
const mill = { id: "m", name: "End 2", kind: "flat_end", diameter: 2, shankDiameter: 3, flutes: 2, fluteLength: 30, cutting: [row] } as unknown as Tool;
const drill = { id: "d", name: "Drill 4", kind: "drill", diameter: 4, shankDiameter: 4, flutes: 2, tipAngle: 118, fluteLength: 40, cutting: [row] } as unknown as Tool;
/** A file's text: a move, a spindle start, a tool change or a units line of G-code. */
const GCODE = /\bG[0-3] ?[XYZAF]-?\d|\bG2[01]\b|\bM0?[36]\b|\bS\d{3,}\b/;

function app() {
  let state: AppState = { ...initial, ready: true, tools: [mill, drill], machine: DEFAULT_MACHINE, defaults: DEFAULT_SETUP };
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

const ok = async (host: Host, name: string, input: Record<string, unknown> = {}) => {
  const out = await run(host, name, input);
  expect(out.refused, `${name} ${JSON.stringify(input)}`).toBeUndefined();
  return out;
};

/** A project with one part in it, on the bed. */
async function onTheBed() {
  const host = app();
  bindHost(host);
  await ok(host, "project_new");
  await ok(host, "machine_set", { holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44, backY: -20 } });
  await ok(host, "stock_set", { width: 60, height: 15, thickness: 15, material: "hardwood" });
  const imported = await ok(host, "model_import", { file: { name: "peg.step", text: "peg" } });
  await ok(host, "model_place", { id: imported.model.id, sideUp: "+z", x: 42, y: 0.5, lift: 0.5 });
  return { host, model: imported.model.id as number };
}

async function onTheAxis() {
  const made = await onTheBed();
  await ok(made.host, "stock_set", { held: "axis", bar: "round", diameter: 15, width: 50, tailstock: false });
  return made;
}

/**
 * Cuts kept small: taking a cut made while the bar turns through the list is slow in the simulation. A narrow mill, a part 14
 * across in a bar of 15, a thick neck and a short stretch of profile finished coarsely are enough to ask every command.
 */
const SHORT: Record<string, Record<string, unknown>> = { lathe: { from: 2, to: 4.5, ridge: 0.5, allowance: 0 }, part_off: { neck: 13 } };
const add = async (host: Host, type: string): Promise<string> => (await ok(host, "step_add", { type, task: SHORT[type] })).step.id;

const steps = (host: { now(): AppState }) => host.now().project.steps;

beforeEach(() => vi.stubGlobal("confirm", () => true));

describe.skipIf(!built)("the steps that turn the bar as they cut, by an agent", () => {
  it("are added only on the 4th axis, and of a part", async () => {
    const { host } = await onTheBed();
    for (const type of ["lathe", "part_off"]) expect((await run(host, "step_add", { type })).refused).toBe(NEEDS_THE_AXIS);
    expect(steps(host)).toEqual([]);
  });

  it("are added with the core's defaults, read back and changed, and refused what cannot be", async () => {
    const { host, model } = await onTheAxis();
    // A shape in the drawing, which neither step takes.
    const drawn = { id: 0, outer: [[1, 1], [5, 1], [5, 5]] as [number, number][], holes: [] };
    await host.apply({ type: "updateProject", update: (p) => ({ ...p, design: { ...p.design!, regions: [drawn] } }) });
    expect((await run(host, "step_add", { type: "lathe", shapeIds: [0] })).refused).toContain("holds no shapes");
    expect((await run(host, "step_add", { type: "lathe", task: { model: 99 } })).refused).toContain("99 is none");
    const lathe = await ok(host, "step_add", { type: "lathe" });
    expect(lathe.step).toMatchObject({ name: "Lathe profile 1", type: "lathe", shapeIds: [], task: { model, clearingToolIds: ["m"], allowance: 0.2, ridge: 0.02 } });
    expect(lathe.step.task).not.toHaveProperty("neck");
    expect(lathe.step).not.toHaveProperty("missing", expect.stringContaining("Click shapes"));
    const off = await ok(host, "step_add", { type: "part_off", task: { neck: 0 } });
    expect(off.step).toMatchObject({ name: "Part off 1", task: { model, toolId: "m", neck: 0 } });
    expect(steps(host).map((s) => s.task.type)).toEqual(["lathe", "part_off"]);

    const id = lathe.step.id;
    const changed = await ok(host, "step_update", { id, task: { from: 2, to: 30, allowance: 0.5, ridge: 0.1 } });
    expect(changed.step.task).toMatchObject({ from: 2, to: 30, allowance: 0.5, ridge: 0.1 });
    const whole = await ok(host, "step_update", { id, task: { from: null, to: null } });
    expect(whole.step.task).not.toHaveProperty("from");
    expect(whole.step.task).not.toHaveProperty("to");

    const before = steps(host);
    for (const [task, why] of [
      [{ allowance: 3 }, "from 0 to 2 mm"],
      [{ ridge: 1 }, "0.005 to 0.5"],
      [{ neck: 2 }, "part_off step"],
      [{ from: -1 }, "from 0 to 100000"],
      [{ model: 99 }, "99 is none"],
      [{ clearingToolIds: ["d"] }, "flat end"],
      [{ toolId: "m" }, "not a setting"],
    ] as const)
      expect((await run(host, "step_update", { id, task })).refused, JSON.stringify(task)).toContain(why);
    expect((await run(host, "step_update", { id: off.step.id, task: { neck: 0.2 } })).refused).toContain("0, or from 0.5 to 50 mm");
    expect((await run(host, "step_update", { id: off.step.id, task: { toolId: "d" } })).refused).toContain("flat end");
    expect((await run(host, "step_update", { id, shapeIds: [0] })).refused).toContain("holds no shapes");
    expect((await run(host, "step_add", { type: "lathe", task: { allowance: 3 } })).refused).toContain("from 0 to 2 mm");
    expect((await run(host, "step_add", { type: "lathe", task: { neck: 2 } })).refused).toContain("part_off step");
    expect((await run(host, "step_update", { id: off.step.id, task: { neck: -0.2 } })).refused).toContain("far end alone");
    // The bar's far end is free here: nothing to part the far end off from.
    expect((await run(host, "step_update", { id: off.step.id, task: { end: "far" } })).refused).toContain("Nothing holds the bar's far end");
    expect((await run(host, "step_update", { id: off.step.id, task: { end: "middle" } })).refused).toContain('"chuck" or "far"');
    expect(steps(host)).toBe(before);

    const settings = (await ok(host, "step_settings")).types;
    const of = (type: string) => settings.find((t: any) => t.type === type);
    expect(Object.keys(of("lathe").settings)).toEqual(["model", "from", "to", "clearingToolIds", "allowance", "ridge", "faces"]);
    expect(Object.keys(of("part_off").settings)).toEqual(["model", "toolId", "neck", "end"]);
    expect(of("part_off").optional).toEqual(["end"]);
    expect(of("lathe").setupUsed).toContain("safeHeight");
    expect((await ok(host, "step_update", { id, setup: { safeHeight: 7 } })).step.setup.safeHeight).toBe(7);
  }, undefined);

  it("put a new step above the parting off the list ends in, unless a place is named", async () => {
    const { host } = await onTheAxis();
    const off = await ok(host, "step_add", { type: "part_off", task: SHORT.part_off });
    expect(off).not.toHaveProperty("placed");
    const lathe = await ok(host, "step_add", { type: "lathe", task: SHORT.lathe });
    expect(lathe.placed).toContain('just above "Part off 1"');
    const turn = await ok(host, "step_add", { type: "turn" });
    expect(turn.placed).toContain('just above "Part off 1"');
    expect(steps(host).map((s) => s.task.type)).toEqual(["lathe", "turn", "part_off"]);
    const named = await ok(host, "step_add", { type: "facing", after: off.step.id });
    expect(named).not.toHaveProperty("placed");
    expect(steps(host).at(-1)?.task.type).toBe("facing");
  }, undefined);

  it("part off the far end of a held bar, first, with the tip past the middle", async () => {
    const { host } = await onTheAxis();
    await ok(host, "stock_set", { tailstock: true, width: 80 });
    const chuck = await ok(host, "step_add", { type: "part_off", task: SHORT.part_off });
    expect(chuck.step.task).not.toHaveProperty("end");
    const far = await ok(host, "step_add", { type: "part_off", task: { neck: -0.2 } });
    expect(far.step.task).toMatchObject({ end: "far", neck: -0.2 });
    expect(far.placed).toContain("parted first");
    expect(steps(host).map((s) => s.task.type === "part_off" && (s.task.end ?? "chuck"))).toEqual(["far", "chuck"]);
    const built = await ok(host, "step_build", { id: far.step.id });
    expect(Object.values(built.parts).flatMap((p: any) => p.parted ?? [])).toEqual([expect.objectContaining({ neck: 0, end: "far" })]);
    const back = await ok(host, "step_update", { id: far.step.id, task: { end: "chuck" } });
    expect(back.step.task).toMatchObject({ neck: 0 });
    expect(back.step.task).not.toHaveProperty("end");
  }, undefined);

  it("is told of an older file's neck as it loads it", async () => {
    const { host } = await onTheAxis();
    await ok(host, "stock_set", { tailstock: true, width: 80 });
    await ok(host, "step_add", { type: "lathe", task: SHORT.lathe });
    await ok(host, "step_update", { id: steps(host)[0].id, task: { to: null } });
    const saved = await ok(host, "project_save");
    const load = async (version: number) => ok(host, "project_load", { file: { name: saved.files[0].name, text: JSON.stringify({ ...JSON.parse(saved.files[0].text), formatVersion: version }) } });
    expect((await load(34)).openedNote).toBe(NECK_GONE);
    expect(await load(35)).not.toHaveProperty("openedNote");
  }, undefined);

  it.each([[["lathe"]], [["part_off"]], [["lathe", "part_off"]]])("give the file of %j by the export, whole and of one step", async (types) => {
    const { host } = await onTheAxis();
    const ids: string[] = [];
    for (const type of types) ids.push(await add(host, type));
    for (const id of ids) {
      const one = await ok(host, "step_build", { id });
      expect(one.errors, JSON.stringify(one)).toEqual([]);
      for (const part of Object.values(one.parts)) expect(part).not.toHaveProperty("notGivenOut");
      // The text is the export's alone to give.
      expect(JSON.stringify(one)).not.toMatch(GCODE);
    }
    // The whole list, and one step alone, which of the two steps together is a file joined of less than the stretch.
    for (const input of [{ withProblems: true }, { stepIds: [ids[0]], withProblems: true }]) {
      const out = await ok(host, "gcode_export", input);
      expect(out, JSON.stringify(input)).not.toHaveProperty("notGivenOut");
      expect([out.files.length, out.made.length, out.notMade]).toEqual([1, 1, []]);
      expect(out.files[0].text).toMatch(/\nG93\r?\n/);
      expect(out.files[0].text).toMatch(/\nG1 [^\n(]*A-?\d/);
    }
  }, undefined);

  it.each([["lathe"], ["part_off"]])("log a run of a %s, as dryRun and for real", async (type) => {
    const { host } = await onTheAxis();
    const id = await add(host, type);
    const logOf = () => host.now().tools.find((t) => t.id === "m")?.cutting[0].log ?? [];
    const dry = await ok(host, "step_log_run", { id, dryRun: true });
    expect(dry.logged).toEqual([expect.objectContaining({ toolId: "m", row: "hardwood" })]);
    expect(dry.logged[0].logged.run.files).toEqual(dry.files);
    expect(dry.files).toHaveLength(1);
    expect(dry.logged[0].minutes).toBeGreaterThan(0);
    expect(logOf()).toEqual([]);
    const done = await ok(host, "step_log_run", { id });
    expect(done.logged).toHaveLength(1);
    expect(logOf()).toHaveLength(1);
  }, undefined);

  it("withhold a file with a problem from the export unless it is asked for, with no text", async () => {
    const { host } = await onTheAxis();
    // A mill whose flutes are shorter than the neck is deep: its shank, wider than it cuts, meets material.
    await host.apply({ type: "setTools", tools: [{ ...mill, fluteLength: 1 }, drill] });
    const id = (await ok(host, "step_add", { type: "part_off", task: { neck: 8 } })).step.id;
    const built = await ok(host, "step_build", { id });
    const problems = Object.values(built.parts).flatMap((part: any) => part.problems ?? []);
    expect(problems.length, JSON.stringify(built)).toBeGreaterThan(0);
    const out = await ok(host, "gcode_export", {});
    expect([out.files, out.made]).toEqual([[], []]);
    expect(out.withheld).toEqual([expect.objectContaining({ steps: ["Part off 1"] })]);
    expect(out).not.toHaveProperty("notGivenOut");
    expect(JSON.stringify(out)).not.toMatch(/\bG9[34]\b|\bG2[01]\b/);
  }, undefined);

  it("give a profile moved to another part all of it, but for the ends the call names", async () => {
    const { host, model } = await onTheAxis();
    await host.apply({ type: "updateProject", update: (p) => ({ ...p, design: { ...p.design!, models: [...p.design!.models!, { ...p.design!.models![0], id: model + 1 }] } }) });
    const id = (await ok(host, "step_add", { type: "lathe", task: { model, from: 2, to: 6 } })).step.id;
    const task = async (change: Record<string, unknown>) => (await ok(host, "step_update", { id, task: change })).step.task;
    expect(await task({ model })).toMatchObject({ from: 2, to: 6 });
    const moved = await task({ model: model + 1 });
    expect(moved).not.toHaveProperty("from");
    expect(moved).not.toHaveProperty("to");
    await task({ from: 1, to: 5 });
    const named = await task({ model, from: 3 });
    expect(named.from).toBe(3);
    expect(named).not.toHaveProperty("to");
  }, undefined);

  it("say what the file came to and what the check found round the bar", async () => {
    const { host } = await onTheAxis();
    const lathe = await add(host, "lathe");
    const off = await add(host, "part_off");
    const one = await ok(host, "step_build", { id: lathe });
    expect(Object.values(one.parts)[0]).toMatchObject({ slowest: expect.any(Number) });
    const parted = await ok(host, "step_build", { id: off });
    expect((Object.values(parted.parts)[0] as any).parted).toEqual([expect.objectContaining({ neck: 13 })]);
    const part = (await ok(host, "timeline_build")).againstModels[0];
    expect(part.leftRound.overOutline.most).toBeGreaterThan(0);
    expect(part.says).toContain("which turning leaves");
    expect(part).not.toHaveProperty("notCheckedRound");
  }, undefined);
});
