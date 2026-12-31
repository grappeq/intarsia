// An agent lists a part's pegs and drawn threads, adds a thread on the bar by their ids and by a table's size, and reads it back.
// The core is the real one behind the worker the page runs; the reader and the browser's store are made up.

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
import { NEEDS_THE_AXIS } from "../model/turningNew";
import { DEFAULT_MACHINE, DEFAULT_SETUP } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { lineNamed } from "./barThread";
import { runCommand } from "./commands";
import { bindHost, type Host } from "./host";

const AROUND = 72;

/** A part round about X, `length` long, whose radius at (x, angle) is `radius`, with a ring of vertices at each of `places(angle)`. */
function turned(length: number, places: (angle: number) => number[], radius: (x: number, angle: number) => number) {
  const columns = Array.from({ length: AROUND + 1 }, (_, j) => {
    const angle = (j / AROUND) * 2 * Math.PI;
    return places(angle).map((x) => {
      const at = Math.min(length, Math.max(0, x));
      const r = radius(at, angle);
      return [at, r * Math.cos(angle), r * Math.sin(angle)];
    });
  });
  const out: number[] = [];
  for (let j = 0; j < AROUND; j++) {
    const [a, b] = [columns[j], columns[j + 1]];
    for (let i = 0; i + 1 < a.length; i++) out.push(...a[i], ...b[i], ...b[i + 1], ...a[i], ...b[i + 1], ...a[i + 1]);
    out.push(0, 0, 0, ...b[0], ...a[0], length, 0, 0, ...a[a.length - 1], ...b[b.length - 1]);
  }
  const triangles = new Float32Array(out);
  const size = [0, 1, 2].map((axis) => {
    const of = triangles.filter((_, i) => i % 3 === axis);
    return Math.max(...of) - Math.min(...of);
  });
  return { triangles, size, bodies: 1, kinds: {} };
}

/** A plain round peg 6 across. */
const plain = () => turned(12, () => Array.from({ length: 13 }, (_, i) => i), () => 3);

/** A peg with an M6 × 1 right hand thread drawn on it, from end to end. */
function threaded() {
  const flank = 0.6134 * Math.tan(Math.PI / 6);
  const marks = [0, 1 / 6, 1 / 6 + flank, 1 - flank];
  const radius = (x: number, angle: number) => {
    // Where this place lies in a pitch, from where the root's flat begins.
    const u = (((x - angle / (2 * Math.PI)) % 1) + 1) % 1;
    const root = 3 - 0.6134;
    if (u <= 1 / 6) return root;
    if (u < 1 / 6 + flank) return root + (0.6134 * (u - 1 / 6)) / flank;
    if (u <= 1 - flank) return 3;
    return 3 - (0.6134 * (u - (1 - flank))) / flank;
  };
  return turned(12, (angle) => Array.from({ length: 15 }, (_, k) => k - 1).flatMap((k) => marks.map((m) => k + m + angle / (2 * Math.PI))), radius);
}

const row = { material: "hardwood", rpm: 10000, feed: 600, plunge: 200, stepover: 0.4, stepdown: 1 };
const tool = (id: string, kind: string, more: object = {}) => ({ id, name: `${kind} ${id}`, kind, diameter: 3, shankDiameter: 3, flutes: 2, fluteLength: 12, cutting: [row], ...more }) as unknown as Tool;
const vee = tool("v", "v_bit", { tipAngle: 60, tipDiameter: 0.1 });
const blunt = tool("w", "v_bit", { tipAngle: 90, tipDiameter: 0.1 });
const flat = tool("f", "flat_end");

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

/** A project with the part in it, on the bar; `text` tells one made-up file from another. */
async function project(part: ReturnType<typeof turned>, text: string, tools: Tool[] = [vee, blunt, flat]) {
  mocks.part = part;
  vi.stubGlobal("confirm", () => true);
  const host = app(tools);
  bindHost(host);
  await ok(host, "project_new");
  await ok(host, "machine_set", { holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44, backY: -20 } });
  await ok(host, "stock_set", { width: 60, height: 15, thickness: 15, material: "hardwood" });
  const imported = await ok(host, "model_import", { file: { name: "peg.stl", text } });
  const model = imported.model.id as number;
  await ok(host, "stock_set", { held: "axis", bar: "round", diameter: 6, width: 60, tailstock: false });
  // The part's axis on the bar's.
  await ok(host, "model_place", { id: model, sideUp: "+z", x: 30, y: 3 - part.size[1] / 2, lift: 3 - part.size[2] / 2 });
  return { host, model };
}

const kept = (host: Host) => host.state().project.steps[0].task as any;

describe("a table's thread by its name", () => {
  it("is found however its cross is written", () => {
    expect(lineNamed("M6×1")?.line).toMatchObject({ diameter: 6, pitch: 1 });
    expect(lineNamed("m6 x 1")?.line).toMatchObject({ name: "M6×1" });
    expect(lineNamed("#10-32")?.standard).toBe("unf");
    expect(lineNamed("M6")).toBeUndefined();
  });
});

describe.skipIf(!built)("a thread on the bar, by an agent", () => {
  it("lists the pegs of a part", async () => {
    const { host } = await project(plain(), "listed");
    const got = await ok(host, "model_faces");
    expect(got.pegs).toHaveLength(1);
    expect(got.pegs[0]).toMatchObject({ id: 0, across: expect.closeTo(6, 1) });
    expect(got.pegs[0].threads.map((t: any) => t.name)).toContain("M6×1");
    expect(got.threads).toEqual([]);
  }, undefined);

  it("adds a step by a peg, with the thread the list offers and the only V that can cut it", async () => {
    const { host } = await project(plain(), "peg");
    const added = await ok(host, "step_add", { type: "bar_thread", task: { peg: 0 } });
    const [peg] = (await ok(host, "model_faces")).pegs;
    expect(added.step.task).toMatchObject({ diameter: 6, pitch: 1, toolId: "v", onPeg: 0 });
    expect(added.step.task.said).toContain("M6×1, ");
    expect(added.step.missing).toBeNull();
    expect(kept(host).from).toBeCloseTo(peg.from, 2);
    expect(kept(host)).not.toHaveProperty("peg");
    expect(kept(host)).not.toHaveProperty("drawn");

    const id = added.step.id;
    const task = async (change: Record<string, unknown>) => (await ok(host, "step_update", { id, task: change })).step.task;
    await task({ size: "M6x0.75", hand: "left", starts: 2, fit: "exact", thinner: 0.1, ridge: 0.05, twice: true });
    expect(kept(host)).toMatchObject({ diameter: 6, pitch: 0.75, hand: "left", starts: 2, fit: "exact", thinner: 0.1, ridge: 0.05, twice: true });
    expect(kept(host)).not.toHaveProperty("size");
    await task({ twice: false, from: 1, to: 8 });
    expect(kept(host)).toMatchObject({ from: 1, to: 8 });
    expect(kept(host)).not.toHaveProperty("twice");
    // A size named with a peg is kept.
    await task({ peg: 0, size: "M5×0.8" });
    expect(kept(host)).toMatchObject({ diameter: 5, pitch: 0.8 });
    expect((await ok(host, "project_get")).steps[0].task).toMatchObject({ onPeg: 0, pitch: 0.8 });
    await task({ from: null, to: null });
    expect((await ok(host, "project_get")).steps[0].missing).toContain("No peg is picked");
  }, undefined);

  it("adds a step by a table's size and a typed stretch, and builds it", async () => {
    const { host } = await project(plain(), "typed");
    const added = await ok(host, "step_add", { type: "bar_thread", task: { size: "M6×1", from: 0, to: 12 } });
    const made = await ok(host, "step_build", { id: added.step.id });
    expect(made.errors, JSON.stringify(made)).toEqual([]);
  }, undefined);

  it("cuts a drawn thread by its place, and takes none of its numbers", async () => {
    const { host } = await project(threaded(), "drawn");
    const listed = await ok(host, "model_faces");
    expect(listed.threads).toHaveLength(1);
    expect(listed.threads[0]).toMatchObject({ id: 0, name: "M6×1", hand: "right", starts: 1 });
    expect(listed.grooves[listed.threads[0].grooves[0]].looksLikeThread).toBe(true);

    const added = await ok(host, "step_add", { type: "bar_thread", task: { drawn: 0, thinner: 0.05 } });
    expect(added.step.task).toMatchObject({ drawn: 0, thinner: 0.05 });
    expect(added.step.task.said).toContain("M6×1, right hand");
    expect(added.step.task).not.toHaveProperty("diameter");
    expect(kept(host).drawn).toHaveLength(3);
    const id = added.step.id;
    const before = host.state().project.steps;
    for (const task of [{ size: "M6×1" }, { diameter: 8 }, { hand: "left" }, { starts: 2 }, { fit: "exact" }, { from: 1 }, { to: 9 }, { peg: 0, drawn: 0 }, { pitch: 1 }]) {
      const got = await run(host, "step_update", { id, task });
      expect(got.refused, JSON.stringify(task)).toContain("A thread drawn on the part is cut by the drawing's numbers");
    }
    expect((await run(host, "step_add", { type: "bar_thread", task: { drawn: 0, size: "M6×1" } })).refused).toContain("task.size is not taken");
    expect((await run(host, "step_update", { id, task: { drawn: 1 } })).refused).toContain("1 is no drawn thread");
    expect(host.state().project.steps).toBe(before);
    await ok(host, "step_update", { id, task: { drawn: null, size: "M6×1", from: 1, to: 9 } });
    expect(kept(host)).not.toHaveProperty("drawn");
    expect(kept(host)).toMatchObject({ from: 1, to: 9 });
  }, undefined);

  it("refuses in words what is not right, and changes nothing", async () => {
    const { host } = await project(plain(), "refused");
    const id = (await ok(host, "step_add", { type: "bar_thread", task: { peg: 0 } })).step.id;
    const before = host.state().project.steps;
    for (const [task, why] of [
      [{ peg: 4 }, '4 is no peg of "peg'],
      [{ peg: "0" }, "the id of a peg"],
      [{ peg: 0, from: 1 }, "name the peg, or type the ends"],
      [{ drawn: 0 }, "which has none"],
      [{ drawn: [1, 2, 3] }, "the id of a drawn thread"],
      [{ size: "M6" }, "is no thread of the tables"],
      [{ size: "M6×1", pitch: 0.75 }, "has a pitch of 1"],
      [{ diameter: 31 }, "from 1 to 30 mm"],
      [{ diameter: 0.5 }, "from 1 to 30 mm"],
      [{ pitch: 0.1 }, "from 0.2 to 4 mm"],
      [{ diameter: 6, pitch: 3 }, "under half its diameter"],
      [{ starts: 0 }, "1 to 8 starts"],
      [{ starts: 9 }, "1 to 8 starts"],
      [{ starts: 1.5 }, "1 to 8 starts"],
      [{ thinner: -0.3 }, "from -0.2 to 0.5 mm"],
      [{ thinner: 0.6 }, "from -0.2 to 0.5 mm"],
      [{ ridge: 0.001 }, "from 0.005 to 0.5 mm"],
      [{ ridge: 1 }, "from 0.005 to 0.5 mm"],
      [{ hand: "both" }, '"right" or "left"'],
      [{ fit: "tight" }, '"as_bought" or "exact"'],
      [{ twice: 1 }, "true or false"],
      [{ from: 5, to: 5 }, "less than task.to"],
      [{ from: "1" }, "a number of mm"],
      [{ from: -1 }, "from 0 to 100000"],
      [{ toolId: "f" }, "task.toolId takes"],
      [{ at: 1 }, "task.at is not a setting"],
      [{ model: 99 }, "99 is none"],
    ] as const) {
      const got = await run(host, "step_update", { id, task });
      expect(got.refused, JSON.stringify(task)).toContain(why);
    }
    expect((await run(host, "step_add", { type: "bar_thread", shapeIds: [1] })).refused).toContain("holds no shapes");
    expect(host.state().project.steps).toBe(before);
    // A V blunter than 60 degrees is chosen, as on the panel, and the file is refused.
    await ok(host, "step_update", { id, task: { toolId: "w" } });
    expect((await ok(host, "step_build", { id })).errors.join(" ")).toContain("is a V of 90°");
    await ok(host, "stock_set", { held: "bed" });
    expect((await run(host, "step_update", { id, task: { peg: 0 } })).refused).toBe(NEEDS_THE_AXIS);
    expect((await run(host, "step_add", { type: "bar_thread" })).refused).toBe(NEEDS_THE_AXIS);
  }, undefined);

  it("adds a step with no peg and says what it lacks", async () => {
    const { host } = await project(plain(), "bare", [blunt]);
    const added = await ok(host, "step_add", { type: "bar_thread" });
    expect(added.step.task.toolId).toBeNull();
    expect(added.step.missing).toContain("No peg is picked");
  }, undefined);

  it("tells the settings", async () => {
    const { host } = await project(plain(), "settings");
    const [told] = (await ok(host, "step_settings", { type: "bar_thread" })).types;
    expect(told).toMatchObject({ type: "bar_thread", what: "Thread on the bar", optional: ["drawn", "from", "to", "twice"], defaults: { fit: "as_bought", thinner: 0, ridge: 0.02 } });
    expect(Object.keys(told.settings)).toEqual(expect.arrayContaining(["model", "peg", "drawn", "size", "diameter", "pitch", "hand", "starts", "fit", "thinner", "toolId", "ridge", "twice"]));
  }, undefined);
});
