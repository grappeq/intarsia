// An agent lists a part's grooves, adds a step of them by their ids and reads them back. The core is the real one behind the worker
// the page runs; the reader and the browser's store are made up.

import { describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

const mocks = vi.hoisted(() => ({ part: null as unknown }));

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
import { shownFromList } from "../model/listShown";
import { NEEDS_THE_AXIS } from "../model/turningNew";
import { DEFAULT_MACHINE, DEFAULT_SETUP } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import { bindHost, type Host } from "./host";

/** A bar 10 across and 20 long with straight grooves, one for each floor radius, evenly round. No faces, as of an STL file. */
function grooved(floors: number[]) {
  const step = 72 / floors.length;
  const ring = Array.from({ length: 72 }, (_, k) => {
    const [r, a] = [k % step <= 4 ? floors[Math.floor(k / step)] : 5, (k * 5 * Math.PI) / 180];
    return [r * Math.cos(a), r * Math.sin(a)];
  });
  const triangles = new Float32Array(
    ring.flatMap(([y, z], k) => {
      const [v, w] = ring[(k + 1) % ring.length];
      return [0, y, z, 20, v, w, 20, y, z, 0, y, z, 0, v, w, 20, v, w, 0, 0, 0, 0, v, w, 0, y, z, 20, 0, 0, 20, y, z, 20, v, w];
    }),
  );
  const size = [0, 1, 2].map((axis) => {
    const of = triangles.filter((_, i) => i % 3 === axis);
    return Math.max(...of) - Math.min(...of);
  });
  return { triangles, size, bodies: 1, kinds: {} };
}

const row = { material: "hardwood", rpm: 10000, feed: 600, plunge: 200, stepover: 0.4, stepdown: 1 };
const tool = (id: string, kind: string, diameter: number) => ({ id, name: `${kind} ${diameter}`, kind, diameter, shankDiameter: 3, flutes: 2, fluteLength: 12, cutting: [row] }) as unknown as Tool;
const ball = tool("b", "ball_end", 1);
const drill = tool("d", "drill", 2);

function app(tools: Tool[]) {
  let state: AppState = { ...initial, ready: true, tools, machine: DEFAULT_MACHINE, defaults: DEFAULT_SETUP };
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

/** A project with the part in it; `text` tells one made-up file from another, whose mesh is kept by it. */
async function project(part: ReturnType<typeof grooved>, text: string, onAxis = true) {
  mocks.part = part;
  vi.stubGlobal("confirm", () => true);
  const host = app([ball, drill]);
  bindHost(host);
  await ok(host, "project_new");
  await ok(host, "machine_set", { holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44, backY: -20 } });
  await ok(host, "stock_set", { width: 60, height: 15, thickness: 15, material: "hardwood" });
  const imported = await ok(host, "model_import", { file: { name: "peg.stl", text } });
  const model = imported.model.id as number;
  await ok(host, "model_place", { id: model, sideUp: "+z", x: 30, y: 7.5 - part.size[1] / 2, lift: 7.5 - part.size[2] / 2 });
  if (onAxis) await ok(host, "stock_set", { held: "axis", bar: "round", diameter: 15, width: 60, tailstock: false });
  return { host, model };
}

describe.skipIf(!built)("grooves, by an agent", () => {
  it("lists them beside the faces, which a part without faces does not stop", async () => {
    const { host, model } = await project(grooved([4, 4, 4]), "listed");
    const got = await ok(host, "model_faces");
    expect(got).toMatchObject({ model, faceCount: 0, faces: [] });
    expect(got.noFaces).toEqual(expect.any(String));
    expect(got.grooves.map((g: any) => [g.id, g.kind])).toEqual([[0, 0], [1, 0], [2, 0]]);
    expect(got.grooves[0]).toMatchObject({ length: expect.closeTo(20, 1), depth: expect.closeTo(1, 1) });
    expect(got).not.toHaveProperty("groovesRefused");
  }, undefined);

  it("adds a step by ids, updates it and reads it back", async () => {
    const { host } = await project(grooved([4, 4, 4]), "added");
    const added = await ok(host, "step_add", { type: "grooves", task: { picked: [1] } });
    const id = added.step.id;
    // The only mill that can cut a groove is chosen, not the drill.
    expect(added.step.task).toMatchObject({ picked: [1], clearingToolIds: ["b"], ridge: 0.02 });
    expect(added.step.task.said).toContain("1 groove, from ");
    const kept = () => host.now().project.steps[0].task as any;
    expect(kept().picked).toHaveLength(1);
    expect(kept().picked[0]).toHaveLength(3);
    expect(kept()).not.toHaveProperty("addAllAlike");
    // Its cuts turn the bar, so its preview is of the list, as a lathe profile's is.
    expect(shownFromList(host.now().project, id)).toBe(true);

    const task = async (change: Record<string, unknown>) => (await ok(host, "step_update", { id, task: change })).step.task;
    expect((await task({ addAllAlike: true })).picked).toEqual([1, 0, 2]);
    expect((await task({ picked: [2, 0, 2], twice: true })).picked).toEqual([2, 0]);
    expect(kept().twice).toBe(true);
    await task({ twice: false });
    expect(kept()).not.toHaveProperty("twice");
    expect((await task({ ridge: 0.05 })).picked).toEqual([2, 0]);
    expect((await ok(host, "project_get")).steps[0].task).toMatchObject({ picked: [2, 0], ridge: 0.05 });
    expect((await task({ picked: [] })).picked).toEqual([]);

    await task({ picked: [0], addAllAlike: true });
    const made = await ok(host, "step_build", { id });
    expect(made.errors, JSON.stringify(made)).toEqual([]);
  }, undefined);

  it("holds one kind in a step, and takes the other kind in a step of its own", async () => {
    const { host } = await project(grooved([4, 3, 4]), "kinds");
    const listed = (await ok(host, "model_faces")).grooves;
    const odd = listed.findIndex((g: any) => g.depth > 1.5);
    const alike = listed.map((g: any) => g.id).filter((i: number) => i !== odd);
    const before = host.now().project.steps;
    expect((await run(host, "step_add", { type: "grooves", task: { picked: [alike[0], odd] } })).refused).toBe(`Grooves ${alike[0]} and ${odd} are of two kinds, and one step holds one kind: add a step for each.`);
    expect(host.now().project.steps).toBe(before);
    const first = await ok(host, "step_add", { type: "grooves", task: { picked: [alike[0]], addAllAlike: true } });
    expect(first.step.task.picked).toEqual(alike);
    const second = await ok(host, "step_add", { type: "grooves", task: { picked: [odd], addAllAlike: true } });
    expect(second.step.task.picked).toEqual([odd]);
    expect((await run(host, "step_update", { id: first.step.id, task: { picked: [odd, alike[1]] } })).refused).toContain("one step holds one kind");
    expect((await ok(host, "project_get")).steps.map((s: any) => s.task.picked)).toEqual([alike, [odd]]);
  }, undefined);

  it("refuses an id that is none, shapes, the bed and settings that are not right", async () => {
    const { host } = await project(grooved([4, 4, 4]), "refused");
    const id = (await ok(host, "step_add", { type: "grooves" })).step.id;
    const before = host.now().project.steps;
    for (const [task, why] of [
      [{ picked: [3] }, '3 is no groove of "peg'],
      [{ picked: [-1] }, "-1 is no groove"],
      [{ picked: [[1, 2, 3]] }, "list of groove ids"],
      [{ addAllAlike: true }, "none is picked"],
      [{ addAllAlike: 1 }, "true or false"],
      [{ at: [1, 2, 3] }, "task.at is not a setting"],
      [{ clearingToolIds: ["d"] }, "task.clearingToolIds takes"],
      [{ ridge: 2 }, "ridge"],
      [{ model: 99 }, "99 is none"],
    ] as const) {
      const got = await run(host, "step_update", { id, task });
      expect(got.refused, JSON.stringify(task)).toContain(why);
    }
    expect((await run(host, "step_update", { id, shapeIds: [999] })).refused).toBeDefined();
    expect((await run(host, "step_add", { type: "grooves", shapeIds: [1] })).refused).toBeDefined();
    expect(host.now().project.steps).toBe(before);
    await ok(host, "stock_set", { held: "bed" });
    expect((await run(host, "step_update", { id, task: { picked: [0] } })).refused).toBe(NEEDS_THE_AXIS);
    expect((await run(host, "step_add", { type: "grooves" })).refused).toBe(NEEDS_THE_AXIS);
  }, undefined);

  it("adds no step for a part with no groove", async () => {
    const { host } = await project(grooved([5]), "smooth");
    expect((await run(host, "step_add", { type: "grooves" })).refused).toContain('No groove was found on "peg');
    expect(host.now().project.steps).toEqual([]);
  }, undefined);

  it("says how many picked grooves are gone", async () => {
    const { host } = await project(grooved([4, 4, 4]), "gone");
    const id = (await ok(host, "step_add", { type: "grooves", task: { picked: [0] } })).step.id;
    await host.apply({ type: "updateStep", id, update: (step: any) => ({ ...step, task: { ...step.task, picked: [...step.task.picked, [100, 100, 100]] } }) });
    expect((await ok(host, "project_get")).steps[0].task).toMatchObject({ picked: [0], stale: "1 picked groove is not there any more: pick the grooves again." });
  }, undefined);

  it("tells the settings", async () => {
    const { host } = await project(grooved([4]), "settings");
    const [told] = (await ok(host, "step_settings", { type: "grooves" })).types;
    expect(told).toMatchObject({ type: "grooves", defaults: { type: "grooves", picked: [], clearingToolIds: [], ridge: 0.02 }, optional: ["twice"] });
    expect(Object.keys(told.settings)).toEqual(["model", "picked", "addAllAlike", "clearingToolIds", "ridge", "twice"]);
  }, undefined);
});
