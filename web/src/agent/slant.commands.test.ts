// An agent does all of a bar on the 4th axis at a slant by commands alone: an empty project, a part with a flat at 30 degrees, the
// bar turned to that face, the part's shapes of the angle drilled and pocketed, the list built and looked at, and the files given by the
// export alone. The core is the real one behind the worker the page runs; the reader, the browser's store and the pictures are made up.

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
vi.mock("./render", async (original) => ({
  ...(await original<typeof import("./render")>()),
  reliefPng: () => ({ data: "PNG", width: 10, height: 10, lowest: -2, highest: 0, through: false }),
}));

if (built) {
  vi.stubGlobal("self", worker.self);
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
}

import type { Project, Tool } from "../core/types";
import { blockPart } from "../model/edgeMesh";
import { angleOfKey } from "../model/shapeFaces";
import type { PartFace } from "../model/reader";
import { DEFAULT_MACHINE, DEFAULT_SETUP } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import { bindHost, type Host } from "./host";
import { boardSaid, fileBoardSaid } from "./slant";

// A block with a round hole in its top, tipped 30 degrees back in its file: its flat is up with the bar turned to 30.
const block = blockPart(20, 14, 10, { top: [10, 7, 3, 5] });
const [c, s] = [Math.cos(Math.PI / 6), 0.5];
const tip = ([x, y, z]: number[]): [number, number, number] => [x, y * c + z * s, -y * s + z * c];
const corners = [0, 20].flatMap((x) => [0, 14].flatMap((y) => [0, 10].map((z) => tip([x, y, z]))));
const low = [0, 1, 2].map((k) => Math.min(...corners.map((p) => p[k])));
const size = [0, 1, 2].map((k) => Math.max(...corners.map((p) => p[k])) - low[k]) as [number, number, number];
const tipped = (p: number[]) => tip(p).map((v, k) => v - low[k]) as [number, number, number];
const mesh = new Float32Array(block.mesh.length);
for (let i = 0; i < mesh.length; i += 3) mesh.set(tipped([...block.mesh.slice(i, i + 3)]), i);
const faces = block.faces.map((face) => (face.kind === "plane" ? { ...face, normal: tip(face.normal), reversed: false } : { ...face, axis: tip(face.axis), at: tipped(face.at) })).map((face) => ({ area: 1, meets: [] as number[], ...face, reversed: (face as { reversed?: boolean }).reversed ?? false })) as unknown as PartFace[];
mocks.part = { triangles: mesh, faces, size, bodies: 1, kinds: {} };

/** The flat's normal in the material as it first lay: the part stands as its file has it. */
const FLAT = tip([0, 0, 1]);
/** A file's text: a move, a spindle start, a tool change or a units line of G-code. */
const GCODE = /\bG[0-3] ?[XYZAF]-?\d|\bG2[01]\b|\bM0?[36]\b|\bS\d{3,}\b/;

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const mill = { id: "m", name: "End 4", kind: "flat_end", diameter: 4, shankDiameter: 4, flutes: 2, fluteLength: 45, cutting: [row] } as unknown as Tool;
const drill = { id: "d", name: "Drill 4", kind: "drill", diameter: 4, shankDiameter: 4, flutes: 2, tipAngle: 118, fluteLength: 40, cutting: [row] } as unknown as Tool;

function app() {
  let state: AppState = { ...initial, ready: true, tools: [mill, drill], machine: DEFAULT_MACHINE, defaults: DEFAULT_SETUP };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}

/** Every answer of every command, as text. */
let answers: string[] = [];

async function run(host: Host, name: string, input: Record<string, unknown> = {}): Promise<Record<string, any>> {
  let out: Record<string, any>;
  try {
    out = (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    out = { refused: (e as Error).message };
  }
  answers.push(JSON.stringify(out) ?? "");
  return out;
}

const ok = async (host: Host, name: string, input: Record<string, unknown> = {}) => {
  const out = await run(host, name, input);
  expect(out.refused, `${name} ${JSON.stringify(input)}`).toBeUndefined();
  return out;
};

const slantShapes = (host: { now(): AppState }) => (host.now().project.design?.regions ?? []).filter((r) => r.feature && angleOfKey(r.feature.key) === 30);
const liveShapes = (host: { now(): AppState }) => slantShapes(host).filter((r) => !r.feature!.lost);
const holeOf = (host: { now(): AppState }) => liveShapes(host).find((r) => r.feature!.hole)!;

beforeEach(() => vi.stubGlobal("confirm", () => true));

describe.skipIf(!built)("a bar at a slant, all of it done by an agent", () => {
  it("goes from an empty project to a drilled and pocketed flat at 30 degrees, with the file's text given by the export alone", async () => {
    answers = [];
    const host = app();
    bindHost(host);
    await ok(host, "project_new");
    await ok(host, "machine_set", { holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { axisBelowTop: 80, jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44, backY: -20 } });
    await ok(host, "stock_set", { width: 185, height: 44, thickness: 40, material: "hardwood" });
    await ok(host, "stock_set", { held: "axis", sticksOut: 170, tailstock: false });
    const imported = await ok(host, "model_import", { file: { name: "flat.step", text: "flat" } });
    expect(imported.how).toBe("placed");
    await ok(host, "model_place", { id: imported.model.id, x: 60, y: 12, lift: 5 });
    expect(slantShapes(host)).toEqual([]);

    // A face that leans along the bar, and an end of it, are refused in the core's words, and nothing is changed.
    const before = host.now().project;
    const leans = await run(host, "step_add", { type: "turn", task: { face: [1, 0, 2] } });
    expect(leans.refused).toMatch(/leans along the bar.*Turned to 0.*off level/);
    expect((await run(host, "step_add", { type: "turn", task: { face: [1, 0, 0] } })).refused).toContain("looks along the bar");
    expect((await run(host, "step_add", { type: "turn", task: { face: [0, 0, 0] } })).refused).toContain("task.face is the direction");
    expect((await run(host, "step_add", { type: "turn", task: { face: FLAT, to: 30 } })).refused).toContain("one way only");
    expect(host.now().project).toBe(before);

    const turn = await ok(host, "step_add", { type: "turn", task: { face: FLAT } });
    expect(turn.step).toMatchObject({ turnsOnAxis: true, turnsTo: 30, angle: 30, task: { type: "turn", to: 30 } });
    // The shapes of 30 degrees are written by the command itself, with no hook of the page.
    expect(liveShapes(host).length).toBeGreaterThan(0);
    const turnId = turn.step.id;

    // step_update takes an angle and a face; a leaning face leaves the turn as it was.
    expect((await ok(host, "step_update", { id: turnId, task: { to: 33.5 } })).step.turnsTo).toBe(33.5);
    expect((await run(host, "step_update", { id: turnId, task: { face: [1, 0, 2] } })).refused).toContain("leans along the bar");
    expect(host.now().project.steps[0].task).toMatchObject({ to: 33.5 });
    expect((await ok(host, "step_update", { id: turnId, task: { face: FLAT } })).step.turnsTo).toBe(30);
    expect((await ok(host, "step_settings")).types.find((t: any) => t.type === "turn").note).toContain("task.face turns the bar so that a face is up");

    const got = await ok(host, "project_get");
    const shapes = got.shapes.filter((shape: any) => shape.angle === 30);
    expect(shapes.map((shape: any) => shape.kind).sort()).toEqual(["area", "edge", "edge", "outline"]);
    expect(shapes.filter((shape: any) => shape.hole)).toHaveLength(1);
    for (const shape of shapes) expect(shape).not.toHaveProperty("from");
    for (const shape of shapes) expect(shape.alike ?? []).toEqual([]);
    // The size at the slant is the core's: the bar's box as it lies, not its own 185 by 44 by 40.
    expect(got.steps[0]).toMatchObject({ angle: 30, size: { width: 185 } });
    expect(got.steps[0].size.thickness).toBeCloseTo(22 + 40 * c, 2);

    const hole = holeOf(host);
    const drilled = await ok(host, "step_add", { type: "drill", shapeIds: [hole.id], task: { toolId: "d" } });
    expect(drilled.became).toBe("tied to the model");
    await ok(host, "step_add", { type: "pocket", shapeIds: [hole.id], task: { clearingToolIds: ["m"] } });

    const list = await ok(host, "timeline_build");
    expect(list.steps.map((step: any) => step.angle)).toEqual([30, 30, 30]);
    expect(list.steps.flatMap((step: any) => step.errors)).toEqual([]);
    expect(list.files[0]).toMatchObject({ turns: [30] });
    expect(list.files[0]).not.toHaveProperty("notGivenOut");
    expect(list.files[0].board.thickness).toBeCloseTo(22 + 40 * c, 0);
    const part = list.againstModels[0];
    expect(part.notChecked.betweenSidesSays).toContain("what still joins");
    expect(part).not.toHaveProperty("leftBetweenSides");

    // What the first build recorded of the tied steps changed the project, and the core keeps a view only of the very project it
    // last took through: built again, it keeps this one's.
    await ok(host, "timeline_build");

    // Looked at from the angle that was cut; any other is refused, never shown as another view.
    const seen = await ok(host, "stock_render", { seenAtAngle: 390 });
    expect(seen).toMatchObject({ seenAtAngle: 30, at: 3, page: { width: 185 } });
    expect(seen.note).toMatch(/fuller than it is/);
    expect((await run(host, "stock_render", { seenAtAngle: 45 })).refused).toContain("only the angles cut at by then have one: 30°");
    expect((await run(host, "stock_render", { seenAtAngle: 30, at: 1 })).refused).toContain("no step has cut by then");
    expect((await run(host, "stock_render", { seenAtAngle: 30, seenFrom: "top" })).refused).toContain("view of its own");

    const made = await ok(host, "step_build", { id: drilled.step.id });
    expect(made.errors).toEqual([]);
    expect(Object.values(made.parts)[0]).not.toHaveProperty("notGivenOut");
    expect((Object.values(made.parts)[0] as any).board.thickness).toBeCloseTo(22 + 40 * c, 1);
    const rendered = await ok(host, "stock_render", { stepId: drilled.step.id });
    expect(rendered.board).toEqual((Object.values(made.parts)[0] as any).board);
    await ok(host, "stock_render");

    // Nothing is faced first, so the simulation finds rapid moves through the bar above the flat: withheld, as on the bed, unless asked.
    const held = await ok(host, "gcode_export");
    expect([held.files, held.withheld.length]).toEqual([[], 1]);
    expect(held).not.toHaveProperty("notGivenOut");
    const exported = await ok(host, "gcode_export", { withProblems: true });
    // Its answer holds the text: left out of what is checked below.
    answers.pop();
    expect(exported).not.toHaveProperty("notGivenOut");
    expect(exported.files).toHaveLength(1);
    expect(exported.files[0].text).toMatch(/^G0 A30(\.0+)?$/m);
    expect(exported.made).toHaveLength(1);
    expect(exported.made[0]).toMatchObject({ fileName: list.files[0].fileName, turns: [30] });
    // Its board at a slant is the core's size for the step, not the box of the bar turned.
    expect(exported.made[0].board).toEqual(list.files[0].board);
    expect(exported.made[0].board.thickness).toBeCloseTo(22 + 40 * c, 0);
    expect(Object.keys(exported.made[0])).toEqual(expect.arrayContaining(["steps", "fileName", "turns", "board", "minutes", "before", "warnings", "notes"]));

    // Kept up through every change that they hang on: the part moved, the stock changed, undone, and the project opened again.
    const at = () => holeOf(host).outer[0];
    const was = at();
    await ok(host, "model_place", { id: imported.model.id, x: 70 });
    expect(at()[0]).toBeCloseTo(was[0] + 10, 2);
    await ok(host, "history_undo");
    expect(at()[0]).toBeCloseTo(was[0], 2);
    expect(at()[1]).toBeCloseTo(was[1], 2);
    await ok(host, "stock_set", { thickness: 50 });
    expect(at()[1]).not.toBeCloseTo(was[1], 1);
    await ok(host, "stock_set", { thickness: 40 });
    expect(at()[1]).toBeCloseTo(was[1], 2);
    // A file kept without the shapes of the angle: they are written again as it is opened.
    const saved = await ok(host, "project_save");
    const file = JSON.parse(saved.files[0].text);
    const drawing = (file.project ?? file).design;
    drawing.regions = drawing.regions.filter((r: any) => !String(r.feature?.key).startsWith("a30:") || r.feature.hole);
    await ok(host, "project_load", { file: { name: saved.files[0].name, text: JSON.stringify(file) } });
    expect(liveShapes(host).map((r) => r.feature!.kind).sort()).toEqual(["area", "edge", "edge", "outline"]);
    await ok(host, "project_get");

    expect(exported.files[0].name).toBe(exported.made[0].fileName);
    expect("G0 A30.000").toMatch(GCODE);
    for (const answer of answers) expect(answer).not.toMatch(GCODE);
  }, undefined);
});

const bar = (tos: (number | null)[]): Project =>
  ({
    base: { thickness: 40, held: "axis" },
    design: { width: 185, height: 44, scale: 1 },
    steps: tos.map((to, i) => (to === null ? { id: `s${i}`, task: { type: "drill" }, regionIds: [] } : { id: `s${i}`, task: { type: "turn", to }, regionIds: [] })),
  }) as unknown as Project;

describe("a board said to an agent at a slant", () => {
  const stock = { width: 1.00049, height: 2, thickness: 3, through: 0 };

  it("is the core's size for the step, and left out where the core has not said it", () => {
    const project = bar([30, null]);
    expect(boardSaid(project, "s1", stock, [])).toEqual({});
    expect(boardSaid(project, "s1", stock, [{ stepId: "s1", face: null, angle: 30, size: [185, 53.04, 56.64] }] as never).board).toMatchObject({ width: 185, height: 53, thickness: 56.6 });
    expect(boardSaid(bar([90, null]), "s1", stock, []).board).toEqual({ width: 1, height: 2, thickness: 3, through: 0 });
  });

  it("is not said of a file whose steps are cut at more than one angle", () => {
    const sides = [{ stepId: "s1", face: null, angle: 30, size: [185, 53, 56] }] as never;
    expect(fileBoardSaid(bar([30, null, 90, null]), ["s1", "s3"], stock, sides)).toEqual({});
    expect(fileBoardSaid(bar([30, null]), ["s1"], stock, sides).board).toMatchObject({ width: 185 });
    expect(fileBoardSaid(bar([90, null, 180, null]), ["s1", "s3"], stock, []).board).toEqual({ width: 1, height: 2, thickness: 3, through: 0 });
  });
});
