// An agent lists a part's faces, picks some for a lathe profile by their ids, and reads back what is picked and how far the bar
// turns. The core is the real one behind the worker the page runs; the reader and the browser's store are made up.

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
import { NO_FACES_STL } from "../model/latheFaces";
import { NEEDS_THE_AXIS } from "../model/turningNew";
import { DEFAULT_MACHINE, DEFAULT_SETUP } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import { bindHost, type Host } from "./host";
import { looks } from "./pickedFaces";

// A square block 8 long and 8 across, lying along X: its faces up, back, down and front, then its two ends.
type P = [number, number, number];
const quad = (a: P, b: P, c: P, d: P) => [a, b, c, a, c, d].flat();
const sides = [
  quad([0, 0, 8], [8, 0, 8], [8, 8, 8], [0, 8, 8]),
  quad([0, 8, 0], [0, 8, 8], [8, 8, 8], [8, 8, 0]),
  quad([0, 0, 0], [0, 8, 0], [8, 8, 0], [8, 0, 0]),
  quad([0, 0, 0], [8, 0, 0], [8, 0, 8], [0, 0, 8]),
  quad([0, 0, 0], [0, 0, 8], [0, 8, 8], [0, 8, 0]),
  quad([8, 0, 0], [8, 8, 0], [8, 8, 8], [8, 0, 8]),
];
const block = {
  triangles: new Float32Array(sides.flat()),
  size: [8, 8, 8],
  bodies: 1,
  kinds: {},
  faces: sides.map((_, i) => ({ kind: "plane", first: 2 * i, count: 2, reversed: false, area: 64, meets: [] })),
};

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 2 };
const mill = { id: "m", name: "End 2", kind: "flat_end", diameter: 2, shankDiameter: 3, flutes: 2, fluteLength: 30, cutting: [row] } as unknown as Tool;

function app() {
  let state: AppState = { ...initial, ready: true, tools: [mill], machine: DEFAULT_MACHINE, defaults: DEFAULT_SETUP };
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
async function project(part: unknown, text: string, onAxis = true) {
  mocks.part = part;
  vi.stubGlobal("confirm", () => true);
  const host = app();
  bindHost(host);
  await ok(host, "project_new");
  await ok(host, "machine_set", { holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44, backY: -20 } });
  await ok(host, "stock_set", { width: 60, height: 15, thickness: 15, material: "hardwood" });
  const imported = await ok(host, "model_import", { file: { name: "block.step", text } });
  const model = imported.model.id as number;
  await ok(host, "model_place", { id: model, sideUp: "+z", x: 42, y: 3.5, lift: 3.5 });
  if (onAxis) await ok(host, "stock_set", { held: "axis", bar: "round", diameter: 15, width: 60, tailstock: false });
  return { host, model };
}

describe("which way a face looks", () => {
  const facing = (...degrees: number[]) =>
    new Float32Array(
      degrees.flatMap((d) => {
        // A triangle whose normal is at the angle: along the bar, then across the normal.
        const a = (d * Math.PI) / 180;
        return [0, 0, 0, 1, 0, 0, 0, Math.cos(a), -Math.sin(a)];
      }),
    );

  it("is one angle of a flat face, a range of a curved one, over 0 too, or all round", () => {
    expect(looks(facing(90, 90), 0, 2)).toEqual({ at: 90 });
    expect(looks(facing(340, 350, 0, 10, 20), 0, 5)).toEqual({ from: 340, to: 20 });
    expect(looks(facing(...Array.from({ length: 36 }, (_, i) => i * 10)), 0, 36)).toBe("all round");
    // Up, but for a hair to either side.
    expect(looks(facing(...Array.from({ length: 36 }, (_, i) => i * 10), 359.999), 0, 37)).toBe("all round");
    expect(looks(facing(359.999, 0), 0, 2)).toEqual({ at: 0 });
    // An opening of 20 degrees in a face of steps of 5 is one.
    expect(looks(facing(...Array.from({ length: 69 }, (_, i) => 10 + i * 5)), 0, 69)).toEqual({ from: 10, to: 350 });
    expect(looks(new Float32Array([0, 0, 0, 0, 1, 0, 0, 0, 1]), 0, 1)).toBeNull();
  });
});

describe.skipIf(!built)("a lathe profile on picked faces, by an agent", () => {
  it("lists a part's faces with what it takes to choose", async () => {
    const { host, model } = await project(block, "listed");
    const got = await ok(host, "model_faces");
    expect([got.model, got.faceCount]).toEqual([model, 6]);
    expect(got.faces[0]).toEqual({ id: 0, kind: "plane", area: 64, from: 0, to: 8, offAxis: 4, looks: { at: 0 } });
    expect(got.faces.slice(1, 4).map((f: any) => f.looks)).toEqual([{ at: 90 }, { at: 180 }, { at: 270 }]);
    expect(got.faces[4]).toMatchObject({ alongBar: true, from: 0, to: 0 });
    expect(got.faces[5]).toMatchObject({ alongBar: true, from: 8, to: 8 });
    expect((await ok(host, "model_faces", { model, start: 5 })).faces.map((f: any) => f.id)).toEqual([5]);
    expect((await run(host, "model_faces", { model: 99 })).refused).toContain("no model 99");
  }, undefined);

  it("lists none on the bed", async () => {
    const { host } = await project(block, "bed", false);
    expect((await run(host, "model_faces")).refused).toBe(NEEDS_THE_AXIS);
  }, undefined);

  it("picks faces by their ids, adds all alike, chooses how the mill moves and goes back to all round", async () => {
    const { host } = await project(block, "picked");
    const added = await ok(host, "step_add", { type: "lathe", task: { faces: { picked: [0] } } });
    const id = added.step.id;
    expect(added.step.task).toMatchObject({ ridge: 0.005, faces: { moves: "along", picked: [0], said: "1 flat face" } });
    // The step keeps what the panel would, and the agent is never told of it.
    const kept = () => (host.now().project.steps[0].task as any).faces;
    expect(kept().picked).toEqual([{ first: 0, count: 2, area: 64, middle: [expect.closeTo(4, 3), expect.closeTo(4, 3), 8] }]);
    expect(JSON.stringify(added)).not.toContain('"middle"');

    const task = async (change: Record<string, unknown>) => (await ok(host, "step_update", { id, task: change })).step.task;
    expect((await task({ faces: { addAllAlike: true } })).faces).toMatchObject({ picked: [0, 1, 2, 3], said: "4 flat faces" });
    expect((await task({ faces: { moves: "round" } })).faces).toMatchObject({ moves: "round", picked: [0, 1, 2, 3] });
    expect((await task({ faces: { picked: [2, 2], moves: "along" } })).faces).toMatchObject({ moves: "along", picked: [2] });
    expect((await ok(host, "project_get")).steps[0].task.faces).toEqual({ moves: "along", picked: [2], said: "1 flat face" });

    const round = await task({ faces: null });
    expect(round).not.toHaveProperty("faces");
    expect(round.ridge).toBe(0.02);
    // A ridge typed stays, either way.
    expect((await task({ faces: { picked: [0] }, ridge: 0.05 })).ridge).toBe(0.05);
    expect((await task({ faces: null })).ridge).toBe(0.05);
    expect((await task({ faces: {} })).ridge).toBe(0.05);
    expect(kept()).toEqual({ moves: "along", picked: [] });
  }, undefined);

  it("refuses what cannot be picked, in one line, and changes nothing", async () => {
    const { host } = await project(block, "refused");
    const id = (await ok(host, "step_add", { type: "lathe" })).step.id;
    const before = host.now().project.steps;
    for (const [faces, why] of [
      [{ picked: [9] }, '9 is no face of "block'],
      [{ picked: [-1] }, "-1 is no face"],
      [{ picked: [0, 4] }, "Face 4 looks along the bar"],
      [{ picked: [{ first: 0, count: 2, area: 64, middle: [4, 4, 8] }] }, "list of face ids"],
      [{ addAllAlike: true }, "none is picked"],
      [{ moves: "sideways" }, '"along" or "round"'],
      [{ ids: [0] }, "task.faces.ids is not a setting"],
      [[0], "task.faces is {"],
    ] as const) {
      const got = await run(host, "step_update", { id, task: { faces } });
      expect(got.refused, JSON.stringify(faces)).toContain(why);
      expect(got.refused).not.toContain("\n");
    }
    expect((await run(host, "step_add", { type: "lathe", task: { faces: { picked: [4] } } })).refused).toContain("looks along the bar");
    expect((await run(host, "step_add", { type: "part_off", task: { faces: { picked: [0] } } })).refused).toContain("not a setting");
    expect(host.now().project.steps).toBe(before);
  }, undefined);

  it("says of a part from an STL that it has no faces", async () => {
    const { faces: _none, ...stl } = block;
    const { host } = await project(stl, "stl");
    expect(await ok(host, "model_faces")).toMatchObject({ faceCount: 0, faces: [], noFaces: NO_FACES_STL });
    expect((await run(host, "step_add", { type: "lathe", task: { faces: { picked: [0] } } })).refused).toBe(NO_FACES_STL);
    expect(host.now().project.steps).toEqual([]);
  }, undefined);

  it("says when a picked face is no longer as the part is read", async () => {
    const { host } = await project(block, "stale");
    const id = (await ok(host, "step_add", { type: "lathe", task: { faces: { picked: [0] } } })).step.id;
    await host.apply({
      type: "updateStep",
      id,
      update: (step: any) => ({ ...step, task: { ...step.task, faces: { moves: "along", picked: [{ ...step.task.faces.picked[0], area: 70 }] } } }),
    });
    const said = (await ok(host, "project_get")).steps[0].task.faces;
    expect(said).toMatchObject({ picked: [], stale: "1 picked face is not as the part is read now: pick the faces again." });
    expect((await run(host, "step_update", { id, task: { faces: { addAllAlike: true } } })).refused).toBe("No picked face is as the part is read now: give task.faces.picked anew.");
    expect((await ok(host, "step_update", { id, task: { faces: { picked: [1] } } })).step.task.faces).toEqual({ moves: "along", picked: [1], said: "1 flat face" });
  }, undefined);

  it("says after a build how far the bar turns, and the minutes", async () => {
    const { host } = await project(block, "built");
    const id = (await ok(host, "step_add", { type: "lathe", task: { faces: { picked: [0, 1] } } })).step.id;
    const made = await ok(host, "step_build", { id });
    expect(made.errors, JSON.stringify(made)).toEqual([]);
    const [file] = Object.values(made.parts) as any[];
    // The two flat faces are two places, the bar held still at each.
    expect(file.barTurns).toEqual([0, 0]);
    expect(file.minutes).toBeGreaterThan(0);
  }, undefined);
});
