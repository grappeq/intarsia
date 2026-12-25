// An agent builds, by commands alone, what the page builds of a bar on the 4th axis: held on the axis, turned to quarter angles, built,
// looked at, and refused its file with the core's line. The core is the real one, so that the words and refusals are its own.

import { beforeEach, describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

type Wasm = typeof import("../wasm/inlay_wasm");
const mocks = vi.hoisted(() => ({ wasm: null as null | Wasm }));

vi.mock("../core/client", () => {
  const w = () => mocks.wasm!;
  const call = async (method: string, ...args: any[]): Promise<any> => {
    switch (method) {
      case "projectToFile":
        return w().projectToFile(JSON.stringify(args[0]));
      case "stepSides":
        return JSON.parse(w().stepSides(JSON.stringify(args[0])));
      case "materialHeld":
        return JSON.parse(w().materialHeld(JSON.stringify(args[0])));
      case "jawsOnBar":
        return JSON.parse(w().jawsOnBar(JSON.stringify(args[0])));
      case "exportSteps":
        return JSON.parse(w().exportSteps(JSON.stringify(args[0]), JSON.stringify(args[1])));
      case "modelMapsLacking":
      case "buildPartsLacking":
        return [];
      case "stepCuts":
        return null;
      case "libraryToFile":
        return w().libraryToFile(JSON.stringify(args[0]));
      case "validateTool":
        return w().validateTool(JSON.stringify(args[0])) ?? null;
      case "oneTrackWidths":
        return JSON.parse(w().oneTrackWidths(JSON.stringify(args[0]), args[1]));
      default:
        throw new Error(`no ${method} in a test`);
    }
  };
  const work = async (_tag: string, _progress: unknown, method: string, project: any): Promise<any> => {
    if (method === "stockTimeline") {
      const timeline = w().stockTimeline(JSON.stringify(project));
      const info = JSON.parse(timeline.info);
      const { snapshotsOf } = await import("../model/maps");
      return { ...info, steps: info.steps.map((s: object, i: number) => ({ ...s, path: timeline.path(i) })), snapshots: snapshotsOf(timeline as never, info.steps.length) };
    }
    if (method === "previewPart") {
      const preview = w().previewPart(JSON.stringify(project), arguments_[0], arguments_[1]);
      return { ...JSON.parse(preview.info), heights: preview.heights, path: preview.path };
    }
    throw new Error(`no ${method} in a test`);
  };
  const arguments_: any[] = [];
  return { core: { call, work: (tag: string, progress: unknown, method: string, project: any, ...more: any[]) => (arguments_.splice(0, 2, ...more), work(tag, progress, method, project)), cancel: () => undefined } };
});

vi.mock("./render", async (original) => ({
  ...(await original<typeof import("./render")>()),
  reliefPng: () => ({ data: "PNG", width: 10, height: 10, lowest: -2, highest: 0, through: false }),
}));

if (built) {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
}

import type { Project, Tool } from "../core/types";
import { JAWS_DEFAULT } from "../state/machineAxis";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { drawnOnAxisWords } from "../model/undersideWaits";
import { takeFiles } from "../components/givenOut";
import { exportStepsOf, stockOf } from "../state/work";
import { guarded } from "./axis";
import { runCommand } from "./commands";
import type { Host } from "./host";

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const mill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, fluteLength: 30, cutting: [row] } as unknown as Tool;
const drill = { id: "d", name: "Drill 4", kind: "drill", diameter: 4, shankDiameter: 4, flutes: 2, tipAngle: 118, fluteLength: 40, cutting: [row] } as unknown as Tool;

const circle = (x: number, y: number, r: number) => Array.from({ length: 32 }, (_, i) => [x + r * Math.cos((2 * Math.PI * i) / 32), y + r * Math.sin((2 * Math.PI * i) / 32)] as [number, number]);

function app() {
  const project: Project = {
    ...newProject("Bar"),
    design: { sourceName: "", width: 185, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: [[80, 15], [110, 15], [110, 35], [80, 35]], holes: [] }, { id: 1, outer: circle(130, 20, 2), holes: [] }] },
    base: { thickness: 40, material: "hardwood" },
  };
  let state: AppState = { ...initial, ready: true, tools: [mill, drill], machine: DEFAULT_MACHINE, defaults: DEFAULT_SETUP, project };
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
const steps = (host: { now(): AppState }) => host.now().project.steps;
/** What stands over the bit, and where the back is: invented numbers. */
const OVER = { holderDiameter: 30, holderHeight: 20, spindleDiameter: 50 };
const AXIS = { jaws: "none", jawsFace: 44, chuckDiameter: 50, tailstockDiameter: 70, axisBelowTop: 80, backY: -20 };
/** A made-up jaw. */
const JAWS = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }, { wide: 9, out: 5 }], thick: 10 };

beforeEach(() => vi.stubGlobal("confirm", () => true));

/** The machine typed, the bar on the axis with the given shape, and a pocket, a turn to 90, a drill, a turn to 180 and a pocket. */
async function list(host: ReturnType<typeof app>, round = false) {
  expect(await run(host, "machine_set", { ...OVER, axis: AXIS })).toMatchObject(OVER);
  const stock = await run(host, "stock_set", { held: "axis", ...(round ? { bar: "round", diameter: 50 } : { height: 60 }), sticksOut: 170, tailstock: true });
  expect(stock.refused).toBeUndefined();
  expect((await run(host, "step_add", { type: "pocket", shapeIds: [0], task: { depth: 3 } })).refused).toBeUndefined();
  expect((await run(host, "step_add", { type: "turn" })).refused).toBeUndefined();
  expect((await run(host, "step_add", { type: "drill", shapeIds: [1], task: { depth: 5 } })).refused).toBeUndefined();
  expect((await run(host, "step_add", { type: "turn", task: { to: 180 } })).refused).toBeUndefined();
  expect((await run(host, "step_add", { type: "pocket", shapeIds: [0], name: "Under", task: { depth: 2 } })).refused).toBeUndefined();
  return stock;
}

describe.skipIf(!built)("a bar on the 4th axis, built by an agent", () => {
  it("is held, read back, built, looked at and given its file", async () => {
    const host = app();
    const stock = await list(host);
    expect(stock.holding).toMatchObject({ held: "axis", bar: "rectangular", length: 185, inChuck: 15, sticksOut: 170, tailstock: true });
    expect(stock.stock).not.toHaveProperty("origin");
    expect(steps(host)[1].task).toEqual({ type: "turn", to: 90 });
    expect(steps(host)[3].task).toEqual({ type: "turn", to: 180 });

    const got = await run(host, "project_get");
    expect(got.holding).toMatchObject({ held: "axis", noToolGoes: { chuck: { reachesTo: 15 } } });
    expect(got.holding).not.toHaveProperty("module");
    expect(got.steps.map((s: any) => s.angle)).toEqual([0, 90, 90, 180, 180]);
    expect(got.steps[1]).toMatchObject({ kind: "turn on the axis", turnsOnAxis: true, turnsTo: 90 });
    expect(got.steps[1]).not.toHaveProperty("moves");
    expect(got.steps[0].side).toBe(1);

    const timeline = await run(host, "timeline_build");
    expect(timeline.refused).toBeUndefined();
    expect(timeline.steps[1]).toMatchObject({ byHand: false, turnsOnAxis: true, turnsTo: 90, angle: 90 });
    // Drawn shapes are not cut on the face at the back: the drill at 90 says so in the core's words, and the others are in the file.
    expect(timeline.steps[2].errors).toEqual([drawnOnAxisWords(90)]);
    expect(timeline.files[0].turns).toEqual([180]);
    expect(timeline.files).toHaveLength(1);
    expect(timeline.files[0]).not.toHaveProperty("notGivenOut");
    expect(timeline.files[0].before[0]).toContain("Tick the Z probe");
    expect(timeline.files[0]).not.toHaveProperty("turnBefore");
    expect(timeline.files[0]).not.toHaveProperty("onEdge");

    const picture = await run(host, "stock_render", {});
    expect(picture.images).toHaveLength(1);
    const under = await run(host, "stock_render", { from: "below" });
    expect(under.from).toBe("below");

    const out = await run(host, "gcode_export");
    expect(out).not.toHaveProperty("notGivenOut");
    expect(out).not.toHaveProperty("turns");
    expect(out.files).toHaveLength(1);
    expect(out.files[0].text).toMatch(/^G0 A180(\.0+)?$/m);
    expect(out.made).toHaveLength(1);
    // The drill failed, so the other two are joined into a file of their own, named as the bed's are.
    expect(out.files[0].name).toBe(out.made[0].fileName);
    expect(out.made[0].fileName).toMatch(/\.(nc|cnc)$/);
    expect(out.made[0]).toMatchObject({ steps: ["Pocket 1", "Under"], turns: [180] });
    expect(out.notMade.map((n: any) => n.step)).toEqual(["Drilling 1"]);
  });

  it("gives the file on every path: picked steps, one step, and with problems", async () => {
    const host = app();
    await list(host);
    const ids = steps(host).map((s) => s.id);
    for (const input of [{ stepIds: [ids[0], ids[2]] }, { stepIds: [ids[4]] }, { withProblems: true }, { stepIds: ids, withProblems: true }]) {
      const out = await run(host, "gcode_export", input);
      expect(out, JSON.stringify(input)).not.toHaveProperty("notGivenOut");
      expect(out.files).toHaveLength(1);
      expect(out.files[0].text).toContain("G0 A");
      expect(out.made[0].turns).toEqual(expect.any(Array));
    }
    const turnOnly = await run(host, "gcode_export", { stepIds: [ids[1]] });
    expect(turnOnly.files).toEqual([]);
    expect(turnOnly.notMade[0].errors[0]).toContain("turn on the 4th axis");
    const one = await run(host, "step_build", { id: ids[0] });
    expect(one.parts.pocket).not.toHaveProperty("notGivenOut");
    expect((await run(host, "step_build", { id: ids[1] })).refused).toContain("turn on the 4th axis");
  });

  it("is saved by the page's own way, the whole file of the list and the joined file of picked steps", async () => {
    const host = app();
    await list(host);
    const project = host.now().project;
    const ids = steps(host).map((s) => s.id);
    const result = await stockOf(project);
    const whole = result.files[0].built!;
    const joined = await exportStepsOf(project, [ids[0], ids[4]]);
    expect(joined.fileName).not.toBe("");
    const saved: [string, string][] = [];
    for (const built of [whole, joined]) expect(takeFiles([{ built, cuts: [{ stepId: ids[0] }] }], (name, text) => saved.push([name, text]))).toEqual([ids[0]]);
    expect(saved.map(([name]) => name)).toEqual([whole.fileName, joined.fileName]);
    for (const [, text] of saved) expect(text).toContain("G0 A");
  });

  it("holds a round bar, with an underside from the fresh stock", async () => {
    const host = app();
    const stock = await list(host, true);
    expect(stock.holding).toMatchObject({ bar: "round", diameter: 50, sweptDiameter: 50 });
    expect(stock.stock).toMatchObject({ thickness: 50, height: 50 });
    expect((await run(host, "stock_render", { at: 0, from: "below" })).from).toBe("below");
  });

  it("says a rectangular bar not yet turned has no underside, in the bar's words", async () => {
    const host = app();
    await list(host);
    expect((await run(host, "stock_render", { at: 0, from: "below" })).refused).toContain("the bar has not been turned");
  });

  it("refuses a turn by hand and an angle on the bed, and leaves the list as it was", async () => {
    const host = app();
    await list(host);
    const before = steps(host);
    expect((await run(host, "step_add", { type: "turn", task: { about: "y", angle: 180 } })).refused).toContain("never by hand");
    expect((await run(host, "step_update", { id: before[1].id, task: { about: "x" } })).refused).toContain("never by hand");
    expect((await run(host, "step_add", { type: "turn", task: { to: 90, about: "x" } })).refused).toContain("one way only");
    expect(steps(host)).toEqual(before);
    expect((await run(host, "step_update", { id: before[1].id, task: { to: -90 } })).refused).toBeUndefined();
    expect(steps(host)[1].task).toEqual({ type: "turn", to: 270 });
    expect((await run(host, "step_update", { id: before[1].id, name: "Quarter" })).refused).toBeUndefined();
    expect(steps(host)[1].task).toEqual({ type: "turn", to: 270 });

    const bed = app();
    expect((await run(bed, "step_add", { type: "turn", task: { to: 90 } })).refused).toContain("held on the bed");
    expect(steps(bed)).toHaveLength(0);
    expect((await run(bed, "step_add", { type: "turn" })).refused).toBeUndefined();
    expect((await run(bed, "step_update", { id: steps(bed)[0].id, task: { to: 90 } })).refused).toContain("held on the bed");
  });

  it("refuses holding changes in words and changes nothing", async () => {
    const host = app();
    expect((await run(host, "stock_set", { width: 250, held: "axis" })).refused).toContain("250 mm long");
    expect(host.now().project.base.held).toBeUndefined();
    expect((await run(host, "stock_set", { tailstock: true })).refused).toContain("held on the bed");
    expect((await run(host, "stock_set", { held: "axis", height: 60, sticksOut: 186 })).refused).toContain("185 mm long");
    expect(host.now().project.design!.height).toBe(150);
    await list(host);
    const before = host.now().project;
    for (const [input, words] of [
      [{ width: 250 }, "250 mm long"],
      [{ held: "bed" }, "turns the bar on the axis"],
      [{ diameter: 50 }, "round bar"],
      [{ origin: { x: "left" } }, "no work origin"],
    ] as const) {
      expect((await run(host, "stock_set", input)).refused, JSON.stringify(input)).toContain(words);
    }
    expect(host.now().project).toBe(before);
    expect((await run(host, "stock_set", { sticksOut: null })).refused).toBeUndefined();
    expect(host.now().project.base.inChuck).toBeUndefined();
  });

  it("gives a refusal for each thing missing as a step's errors, until machine_set has typed them all", async () => {
    const host = app();
    await run(host, "stock_set", { held: "axis", height: 60 });
    await run(host, "step_add", { type: "pocket", shapeIds: [0] });
    const errors = async () => (await run(host, "timeline_build")).steps[0].errors.join(" ");
    expect(await errors()).toContain("with Z fully up, is not known");
    await run(host, "machine_set", { axis: { axisBelowTop: 80 } });
    // The back and the collet have defaults: the bar is asked of next.
    expect(await errors()).toContain("in the chuck");
    await run(host, "stock_set", { sticksOut: 100 });
    expect(await errors()).toContain("jaws are not checked on this bar");
    await run(host, "machine_set", { axis: { jaws: "none" } });
    expect(await errors()).toContain("sweeps");
  });

  it("sets the jaws and the bar's face, reads what a caliper is to find, and cuts once the readings given are those", async () => {
    const host = app();
    const asked: string[] = [];
    vi.stubGlobal("confirm", (text: string) => (asked.push(text), true));
    expect(await run(host, "machine_get")).toMatchObject({ axis: { jaws: { value: JAWS_DEFAULT, typed: false }, jawsFrom: { value: null, typed: false } } });
    const set = await run(host, "machine_set", { ...OVER, axis: { ...AXIS, chuckDiameter: null, jaws: JAWS, jawsFrom: 5, jawsTo: 28 } });
    expect(set.axis).toMatchObject({ jaws: { value: JAWS, typed: true }, jawsFrom: { value: 5, typed: true }, jawsTo: { value: 28, typed: true } });
    expect(asked[0]).toContain("Chuck jaws, each step wide × out (mm): default -> 6 × 20, 7 × 12, 9 × 5; 10 thick");
    expect(host.now().machine.axis).toMatchObject({ jaws: JAWS, jawsFrom: 5, jawsTo: 28 });
    // Named again as it is, nothing is asked.
    expect(await run(host, "machine_set", { axis: { jaws: JAWS } })).toMatchObject({ unchanged: true });
    expect(asked).toHaveLength(1);

    await run(host, "stock_set", { held: "axis", bar: "round", diameter: 50, sticksOut: 170 });
    await run(host, "step_add", { type: "pocket", shapeIds: [0], task: { depth: 3 } });
    const errors = async () => (await run(host, "timeline_build")).steps[0].errors.join(" ");
    const jaws = async () => (await run(host, "project_get")).holding.jaws;
    expect(await jaws()).toMatchObject({ heldOn: "tip", faces: ["tip", "inner", "outer"], readings: [62, 76, 94], checked: false, mostIn: null, rangeWarning: null });
    expect(await errors()).toContain("a caliper reads no more than 62, 76 and 94 mm across them, from their tips back, and not more than 4 mm under that.");
    expect((await run(host, "stock_set", { jawsChecked: [62, 76.03, 94] })).refused).toBeUndefined();
    expect(await jaws()).toMatchObject({ checked: true });
    expect(await errors()).toBe("");
    // Another face takes them back.
    expect((await run(host, "stock_set", { heldOn: "outer" })).refused).toBeUndefined();
    expect(host.now().project.base).toMatchObject({ heldOn: "outer", jawsChecked: { readings: [62, 76.03, 94], of: { heldOn: "tip" } } });
    expect(await jaws()).toMatchObject({ heldOn: "outer", readings: [62], checked: false, mostIn: 8 });
    expect(await errors()).toContain("15 mm of the bar are said to be in the chuck's jaws");
    await run(host, "stock_set", { heldOn: "tip", jawsChecked: null });
    expect(host.now().project.base).not.toHaveProperty("heldOn");
    expect(host.now().project.base).not.toHaveProperty("jawsChecked");
    expect((await run(host, "machine_set", { axis: { jaws: "none" } })).axis.jaws).toEqual({ value: "none", typed: true });
    expect(asked.at(-1)).toContain("9 × 5; 10 thick -> none");
    expect(await jaws()).toBeNull();
    expect(await errors()).toContain("How far the chuck's jaws reach as they turn is not known");
    // Cleared they are the Carvera Air's, to be measured across as any.
    expect((await run(host, "machine_set", { axis: { jaws: null } })).axis.jaws).toEqual({ value: JAWS_DEFAULT, typed: false });
    expect(await jaws()).toMatchObject({ readings: [68.4, 85.2, 103], checked: false });
    expect(await errors()).toContain("a caliper reads no more than 68.4, 85.2 and 103 mm across them");
    // A reading over that is refused, and one under it is not.
    await run(host, "stock_set", { jawsChecked: [68.4, 85.3, 103] });
    expect(await jaws()).toMatchObject({ checked: false });
    await run(host, "stock_set", { jawsChecked: [66, 85.2, 101.5] });
    expect(await jaws()).toMatchObject({ checked: true });
    expect(await errors()).toBe("");
    expect((await run(host, "machine_set", { axis: { jaws: "some" } })).refused).toContain('must be one of "none"');
  });

  it("ticks readings for the jaw, the face and the bar as they are then, and any change of those takes them back", async () => {
    const host = app();
    const machine = (axis: object) => run(host, "machine_set", { ...OVER, axis: { ...AXIS, chuckDiameter: null, jaws: undefined, ...axis } });
    const jaws = async () => (await run(host, "project_get")).holding.jaws;
    const errors = async () => (await run(host, "timeline_build")).steps[0].errors.join(" ");
    await machine({ jaws: JAWS });
    // All in one call: ticked for the bar it makes.
    expect((await run(host, "stock_set", { held: "axis", bar: "round", diameter: 50, sticksOut: 170, jawsChecked: [62, 76, 94] })).holding.jaws).toMatchObject({ checked: true });
    expect(host.now().project.base.jawsChecked).toEqual({ readings: [62, 76, 94], of: { jaws: JAWS, heldOn: "tip", bar: { diameter: 50 }, at: 25 } });
    expect(await jaws()).not.toHaveProperty("tickedFor");
    await run(host, "step_add", { type: "pocket", shapeIds: [0], task: { depth: 3 } });
    expect(await errors()).toBe("");
    // The caliper reads the same across a jaw whose second step stands further out, and across a thicker one.
    for (const other of [{ ...JAWS, thick: 30 }, { ...JAWS, steps: [JAWS.steps[0], { wide: 7, out: 17 }, JAWS.steps[2]] }]) {
      await machine({ jaws: other });
      expect(await jaws()).toMatchObject({ readings: [62, 76, 94], checked: false });
      expect(await errors()).toContain("were checked for other sizes of a jaw than the machine's settings have");
      expect((await run(host, "stock_set", { jawsChecked: [62, 76, 94] })).refused).toBeUndefined();
      expect(host.now().project.base.jawsChecked!.of.jaws).toEqual(other);
      expect(await jaws()).toMatchObject({ checked: true });
    }
    // Another bar, of a size a caliper would not tell; then ticked for that one.
    await run(host, "stock_set", { diameter: 50.02 });
    expect(await jaws()).toMatchObject({ checked: false });
    await run(host, "stock_set", { jawsChecked: [62, 76, 94] });
    expect(await jaws()).toMatchObject({ checked: true });
    // What bears on no jaw leaves it.
    await run(host, "stock_set", { sticksOut: 171, material: "softwood" });
    await machine({ jawsFace: 45 });
    expect(await jaws()).toMatchObject({ checked: true });
  });

  it("ticks nothing where there is no jaw, or not that step of it, and changes nothing", async () => {
    const host = app();
    await list(host);
    const before = host.now().project;
    expect((await run(host, "stock_set", { jawsChecked: [62], sticksOut: 160 })).refused).toContain("say the chuck has no jaws");
    expect(host.now().project).toBe(before);
    await run(host, "machine_set", { axis: { jaws: JAWS } });
    const typed = host.now().project;
    expect((await run(host, "stock_set", { heldOn: "outermost", jawsChecked: [62] })).refused).toContain("have no outermost step");
    // Nor for another jaw than the one typed.
    expect((await run(host, "stock_set", { jawsChecked: { readings: [62], of: {} } })).refused).toBeTruthy();
    expect(host.now().project).toBe(typed);
  });

  it("refuses what is no jaw, no face and no reading, and changes nothing", async () => {
    const host = app();
    await list(host);
    const { machine, project } = host.now();
    for (const jaws of [{ steps: [JAWS.steps[0]], thick: 10 }, { steps: [JAWS.steps[1], JAWS.steps[0]], thick: 10 }, { steps: JAWS.steps }, { ...JAWS, thick: 0 }])
      expect((await run(host, "machine_set", { axis: { jaws } })).refused, JSON.stringify(jaws)).toBeTruthy();
    expect((await run(host, "machine_set", { axis: { jawsFrom: 9, jawsTo: 8 } })).refused).toContain("no more than the furthest");
    expect((await run(host, "stock_set", { heldOn: "middle" })).refused).toBeTruthy();
    for (const jawsChecked of [[], [0], [1, 2, 3, 4, 5]]) expect((await run(host, "stock_set", { jawsChecked })).refused).toBeTruthy();
    expect(host.now().machine).toBe(machine);
    expect(host.now().project).toBe(project);
    const bed = app();
    expect((await run(bed, "stock_set", { heldOn: "inner" })).refused).toBe("The stock is held on the bed.");
  });

  it("gives a step that would hit the chuck its error word for word", async () => {
    const host = app();
    await list(host);
    await run(host, "stock_set", { sticksOut: 90 });
    const errors = (await run(host, "timeline_build")).steps.flatMap((s: any) => s.errors).join(" ");
    expect(errors).toMatch(/chuck|jaws/);
  });
});

describe.skipIf(!built)("the machine's 4th-axis sizes", () => {
  it("are read as typed or the default, set and cleared", async () => {
    const host = app();
    const had = await run(host, "machine_get");
    expect(had.holderDiameter).toBeNull();
    expect(had.axis.jawsFace).toEqual({ value: 39.4, typed: false });
    expect(had.axis.axisBelowTop).toEqual({ value: null, typed: false });
    expect(had.axis.backY).toEqual({ value: -21, typed: false });
    expect(had.axis.tailstockDiameter).toEqual({ value: 47, typed: false });
    expect(had.axis.jaws).toEqual({ value: JAWS_DEFAULT, typed: false });
    expect(had).toMatchObject({ holderHeight: null, spindleDiameter: null });
    const set = await run(host, "machine_set", { axis: { jawsFace: 40, aSign: -1 } });
    expect(set.axis.jawsFace).toEqual({ value: 40, typed: true });
    expect(set.axis.aSign).toEqual({ value: -1, typed: true });
    const cleared = await run(host, "machine_set", { axis: { jawsFace: null } });
    expect(cleared.axis.jawsFace).toEqual({ value: 39.4, typed: false });
  });

  it("sets and clears where the back is, the collet's height and the housing's width", async () => {
    const host = app();
    const set = await run(host, "machine_set", { ...OVER, axis: { backY: -20 } });
    expect(set).toMatchObject({ ...OVER, axis: { backY: { value: -20, typed: true } } });
    expect(host.now().machine).toMatchObject({ ...OVER, axis: { backY: -20 } });
    // 0 is a place of the back too.
    expect((await run(host, "machine_set", { axis: { backY: 0 } })).axis.backY).toEqual({ value: 0, typed: true });
    const cleared = await run(host, "machine_set", { holderHeight: null, axis: { backY: null } });
    expect(cleared).toMatchObject({ holderDiameter: 30, holderHeight: null, spindleDiameter: null, axis: { backY: { value: -21, typed: false } } });
    expect(host.now().machine).not.toHaveProperty("spindleDiameter");
  });

  it("asks as where the back is and the collet's height are set and cleared, a default named where there is one", async () => {
    const host = app();
    const asked: string[] = [];
    vi.stubGlobal("confirm", (text: string) => (asked.push(text), true));
    const lines = () => asked.at(-1)!.split("\n").slice(2, -2);
    await run(host, "machine_set", { holderHeight: 20, axis: { backY: -20 } });
    expect(lines()).toEqual(["Collet height (mm): not typed -> 20", "Where the back is (machine Y, mm): default -> -20"]);
    await run(host, "machine_set", { holderHeight: null, axis: { backY: null } });
    expect(lines()).toEqual(["Collet height (mm): 20 -> not typed", "Where the back is (machine Y, mm): -20 -> default"]);
  });

  it("keeps a housing's width that is there when the collet's height alone is set", async () => {
    const host = app();
    await run(host, "machine_set", OVER);
    const set = await run(host, "machine_set", { holderHeight: 25 });
    expect(set).toMatchObject({ holderHeight: 25, spindleDiameter: 50 });
    expect(host.now().machine).toMatchObject({ holderHeight: 25, spindleDiameter: 50 });
  });

  it("reads, sets and clears the housing's two sides, and refuses one out of range", async () => {
    const host = app();
    const asked: string[] = [];
    vi.stubGlobal("confirm", (text: string) => (asked.push(text), true));
    expect(await run(host, "machine_get")).toMatchObject({ spindleLeft: null, spindleRight: null });
    const set = await run(host, "machine_set", { spindleLeft: 30, spindleRight: 40.5 });
    expect(set).toMatchObject({ spindleLeft: 30, spindleRight: 40.5, spindleDiameter: null });
    expect(asked[0].split("\n").slice(2, -2)).toEqual(["Housing to the left (mm): not typed -> 30", "Housing to the right (mm): not typed -> 40.5"]);
    expect(host.now().machine).toMatchObject({ spindleLeft: 30, spindleRight: 40.5 });
    expect(await run(host, "machine_get")).toMatchObject({ spindleLeft: 30, spindleRight: 40.5 });
    for (const wrong of [0, -5, 250.5]) expect((await run(host, "machine_set", { spindleRight: wrong })).refused).toBeTruthy();
    const cleared = await run(host, "machine_set", { spindleLeft: null });
    expect(cleared).toMatchObject({ spindleLeft: null, spindleRight: 40.5 });
    expect(host.now().machine).not.toHaveProperty("spindleLeft");
  });

  it("gives the core the housing's two sides: the wider to the left asks more of a bit beside the chuck", async () => {
    const least = async (spindleLeft: number) => {
      const host = app();
      expect((await run(host, "machine_set", { holderDiameter: 3, holderHeight: 5, spindleLeft, spindleRight: 1, axis: { ...AXIS, chuckDiameter: 112 } })).refused).toBeUndefined();
      await run(host, "stock_set", { held: "axis", height: 60, sticksOut: 170, tailstock: false });
      await run(host, "step_add", { type: "pocket", shapeIds: [0], task: { depth: 3 } });
      const made = await run(host, "timeline_build");
      expect(made.files[0].errors ?? []).toEqual([]);
      return made.files[0].stickOut[0].least as number;
    };
    expect(await least(200)).toBe(36);
    expect(await least(1)).toBe(30);
  });

  it("refuses a back out of range, and a housing's width with no collet's height, and changes nothing", async () => {
    const host = app();
    const had = host.now().machine;
    for (const backY of [1, -1001]) expect((await run(host, "machine_set", { axis: { backY } })).refused).toContain("from -1000 to 0 mm");
    expect((await run(host, "machine_set", { spindleDiameter: 50 })).refused).toContain("give holderHeight too");
    expect((await run(host, "machine_set", { holderHeight: null, spindleDiameter: 50 })).refused).toContain("give holderHeight too");
    expect((await run(host, "machine_set", { holderHeight: 0 })).refused).toBeTruthy();
    expect(host.now().machine).toBe(had);
  });

  it("refuses a size out of range, a bar the module would not take, and a change not allowed", async () => {
    const host = app();
    expect((await run(host, "machine_set", { axis: { aSign: 2 } })).refused).toBe("The sign of A is 1 or -1.");
    expect((await run(host, "machine_set", { axis: { wrong: 2 } })).refused).toContain("wrong is not something");
    await run(host, "stock_set", { held: "axis", height: 60 });
    expect((await run(host, "machine_set", { axis: { longestBar: 100 } })).refused).toContain("185 mm long");
    expect(host.now().machine.axis).toBeUndefined();
    vi.stubGlobal("confirm", () => false);
    expect((await run(host, "machine_set", { holderDiameter: 30 })).refused).toContain("did not allow");
    expect((await run(host, "machine_set", { holderDiameter: 30, dryRun: true })).dryRun).toBe(true);
    expect(host.now().machine.holderDiameter).toBeUndefined();
  });
});

describe("the bed", () => {
  it("answers as it did: no holding, an origin, no angle", async () => {
    const host = app();
    if (!built) return;
    const got = await run(host, "project_get");
    expect(got).not.toHaveProperty("holding");
    expect(got.stock).toHaveProperty("origin");
  });
});

describe.skipIf(!built)("a change the store would not make", () => {
  it("is refused in the store's line, whatever command asked for it", async () => {
    const host = app();
    await run(host, "stock_set", { held: "axis", height: 60 });
    const safe = guarded(host, (why) => new Error(why));
    const longer: Action = { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, width: 250 } }) };
    await expect(safe.apply(longer)).rejects.toThrow("250 mm long");
    expect(host.now().project.design!.width).toBe(185);
  });
});

describe.skipIf(!built)("stock_set on the path that keeps the axis", () => {
  it("applies an origin given with the bed, on the bed and when leaving the axis", async () => {
    const host = app();
    expect((await run(host, "stock_set", { held: "bed", origin: { z: "bed" } })).stock.origin).toMatchObject({ x: "left", y: "bottom", z: "bed" });
    expect(host.now().project.base.origin).toEqual({ z: "bed" });
    await run(host, "stock_set", { held: "axis", height: 60 });
    expect((await run(host, "stock_set", { held: "bed", origin: { x: "middle" } })).stock.origin).toMatchObject({ x: "middle", z: "bed" });
    await run(host, "stock_set", { held: "bed", origin: { x: "left", z: "top" } });
    expect(host.now().project.base).not.toHaveProperty("origin");
  });

  it("adds nothing to undo for the drawing where the drawing is not changed", async () => {
    for (const round of [false, true]) {
      const host = app();
      await list(host, round);
      const before = host.now();
      for (const input of [{ tailstock: false }, { sticksOut: 160 }, { material: "softwood" }, { width: 185 }, { held: "axis" }]) {
        expect((await run(host, "stock_set", input)).refused).toBeUndefined();
      }
      expect(host.now().undo, String(round)).toBe(before.undo);
      expect(host.now().project.design).toBe(before.project.design);
      await run(host, "stock_set", { width: 190 });
      expect(host.now().undo).toHaveLength(before.undo.length + 1);
    }
  });
});

describe.skipIf(!built)("how a bar lies, as an agent is told it", () => {
  it("says the angle and the face up of a rectangular bar, and no words of the bed", async () => {
    const host = app();
    await list(host);
    const got = await run(host, "project_get");
    expect(got.sides.map((s: any) => s.lie)).toEqual(["at 0°, as it first lay", "at 90°, back face up", "at 180°, face first underneath up"]);
    expect(got.steps.map((s: any) => s.lie)).toEqual(["at 0°, as it first lay", "at 90°, back face up", "at 90°, back face up", "at 180°, face first underneath up", "at 180°, face first underneath up"]);
    expect(got.steps[1]).toMatchObject({ turn: "turned to 90°", up: "back" });
    const timeline = await run(host, "timeline_build");
    const added = await run(host, "step_add", { type: "turn", task: { to: 270 } });
    expect(added.step.lie).toBe("at 270°, front face up");
    for (const said of [got, timeline, added]) expect(JSON.stringify(said)).not.toMatch(/"ends"|"moves":\[|stood on an edge|turned over|as laid down/);
    // One file of three sides says none of them as its own.
    expect(timeline.files[0]).not.toHaveProperty("side");
    expect(timeline.files[0]).not.toHaveProperty("lie");
  });

  it("says the angle alone of a round bar, which has no faces", async () => {
    const host = app();
    await list(host, true);
    const got = await run(host, "project_get");
    expect(got.steps.map((s: any) => s.lie)).toEqual(["at 0°", "at 90°", "at 90°", "at 180°", "at 180°"]);
    expect(got.sides.map((s: any) => s.lie)).toEqual(["at 0°", "at 90°", "at 180°"]);
    for (const step of got.steps) expect(step).not.toHaveProperty("up");
    for (const step of got.steps) expect(step).not.toHaveProperty("front");
  });

  it("describes the turn of the axis in step_settings, not the turn by hand", async () => {
    const host = app();
    const bed = (await run(host, "step_settings", { type: "turn" })).types[0];
    expect(bed.note).toContain("by hand to another way");
    await run(host, "stock_set", { held: "axis", height: 60 });
    const axis = (await run(host, "step_settings", { type: "turn" })).types[0];
    expect(axis.note).toContain("4th axis");
    expect(axis.note).not.toContain("turned by hand to another way");
    expect(Object.keys(axis.settings)).toEqual(["to"]);
    expect(axis.defaults).not.toHaveProperty("about");
  });

  it("gives an inlay the core's line as its error, as the descriptions say", async () => {
    const host = app();
    await list(host);
    expect((await run(host, "step_add", { type: "flat", shapeIds: [1] })).refused).toBeUndefined();
    const inlay = (await run(host, "timeline_build")).steps.at(-1);
    expect(inlay.errors.join(" ")).toContain("an inlay's steps are made with the stock on the bed");
    expect(inlay).not.toHaveProperty("minutes");
  });
});

describe.skipIf(!built)("a run of a file on the axis", () => {
  it("is logged, as on the bed", async () => {
    const host = app();
    await list(host);
    const said = await run(host, "step_log_run", { id: steps(host)[0].id, dryRun: true });
    expect(said.refused).toBeUndefined();
    expect(said.logged.map((row: any) => row.toolId)).toEqual(["m"]);
    expect(host.now().tools).toEqual([mill, drill]);
  });
});

describe.skipIf(!built)("a turn to a slant, by an agent", () => {
  it("is added and changed, and no answer says what is not so of how the bar lies", async () => {
    const host = app();
    await list(host);
    const added = await run(host, "step_add", { type: "turn", task: { to: 30 } });
    expect(added.refused).toBeUndefined();
    expect(added.step).toMatchObject({ lie: "turned to 30°, between the face first up and the back face", turn: "turned to 30°" });
    for (const key of ["up", "front", "moves", "ends"]) expect(added.step).not.toHaveProperty(key);
    // A bar 185 long, 60 deep and 40 thick at 30°: the core's size, worked out from the drawing.
    const { width, depth, thickness } = added.step.size;
    expect([width, depth, thickness].map((n: number) => Math.round(n))).toEqual([185, 72, 65]);

    expect((await run(host, "step_add", { type: "facing" })).refused).toBeUndefined();
    const drawn = await run(host, "step_add", { type: "pocket", shapeIds: [0], name: "Aslant", task: { depth: 2 } });
    expect(drawn.step.waiting.says).toContain("Drawn shapes are not cut with the bar turned to 30° yet");

    const got = await run(host, "project_get");
    expect(got.sidesError).toBeUndefined();
    expect(got.sides.at(-1).lie).toContain("turned to 30°");
    const timeline = await run(host, "timeline_build");
    expect(timeline.refused).toBeUndefined();
    const stock = await run(host, "stock_render", {});
    expect(stock.refused).toBeUndefined();
    const given = await run(host, "gcode_export", { dryRun: true });
    for (const said of [added, drawn, got, timeline, stock, given]) expect(JSON.stringify(said)).not.toMatch(/"up":null|"front":null|NaN|turned over|as laid down|at 30°, at 30°/);

    expect((await run(host, "step_update", { id: steps(host)[1].id, task: { to: 45 } })).refused).toBeUndefined();
    expect(steps(host)[1].task).toEqual({ type: "turn", to: 45 });
  });

  it("says no faces of a round bar, and its diameter as it lies", async () => {
    const host = app();
    await list(host, true);
    const added = await run(host, "step_add", { type: "turn", task: { to: 30 } });
    expect(added.step.lie).toBe("turned to 30°");
    expect(added.step.size).toEqual({ width: 185, depth: 50, thickness: 50 });
    expect(added.step).not.toHaveProperty("up");
  });
});

describe.skipIf(!built)("a second chuck at the far end, by an agent", () => {
  it("says what is at the far end and how wide a second chuck sweeps, and sets both", async () => {
    const host = app();
    const had = await run(host, "machine_get");
    expect(had.axis.farEnd).toEqual({ value: "tailstock", typed: false });
    expect(had.axis.farChuckDiameter).toEqual({ value: 50, typed: false });
    expect((await run(host, "machine_set", { axis: { chuckDiameter: 64 } })).axis.farChuckDiameter).toEqual({ value: 64, typed: false });
    const set = await run(host, "machine_set", { axis: { farEnd: "chuck", farChuckDiameter: 70 } });
    expect(set.axis.farEnd).toEqual({ value: "chuck", typed: true });
    expect(set.axis.farChuckDiameter).toEqual({ value: 70, typed: true });
    expect(host.now().machine.axis).toEqual({ chuckDiameter: 64, farEnd: "chuck", farChuckDiameter: 70 });
    const cleared = await run(host, "machine_set", { axis: { farEnd: null, farChuckDiameter: null } });
    expect(cleared.axis.farEnd).toEqual({ value: "tailstock", typed: false });
    expect(cleared.axis.farChuckDiameter).toEqual({ value: 64, typed: false });
    expect(host.now().machine.axis).toEqual({ chuckDiameter: 64 });
  });

  it("asks the user first, and refuses another word", async () => {
    const host = app();
    const asked: string[] = [];
    vi.stubGlobal("confirm", (text: string) => (asked.push(text), false));
    expect((await run(host, "machine_set", { axis: { farEnd: "chuck" } })).refused).toContain("did not allow");
    expect(asked[0]).toContain("Far end: default -> second chuck");
    expect((await run(host, "machine_set", { axis: { farEnd: "vice" } })).refused).toContain("must be one of");
    expect(host.now().machine.axis).toBeUndefined();
  });

  it("asks in one short line for each size that changes", async () => {
    const host = app();
    const asked: string[] = [];
    vi.stubGlobal("confirm", (text: string) => (asked.push(text), false));
    const axis = { jawsFace: 44, chuckDiameter: 60, tailstockDiameter: 40, farChuckDiameter: 70, longestBar: 190, widestBar: 80, clearance: 3, aSign: -1, turnRate: 3000, axisBelowTop: 80, backY: -20, farEnd: "none" };
    await run(host, "machine_set", { ...OVER, axis });
    expect(asked[0].split("\n").slice(2, -2)).toEqual([
      "Collet width (mm): not typed -> 30",
      "Collet height (mm): not typed -> 20",
      "Housing width (mm): not typed -> 50",
      "Far end: default -> nothing",
      "Jaws' tips from X0 (mm): default -> 44",
      "Chuck and jaws sweep (mm across): default -> 60",
      "Tailstock's body (mm across): default -> 40",
      "Second chuck and jaws sweep (mm across): default -> 70",
      "Longest bar (mm): default -> 190",
      "Widest bar with no warning (mm across): default -> 80",
      "Kept off the chucks and the tailstock (mm): default -> 3",
      "Which way A turns: default -> -1",
      "A turns at (° a minute): default -> 3000",
      "Axis below the collet, Z fully up (mm): not typed -> 80",
      "Where the back is (machine Y, mm): default -> -20",
    ]);
  });

  it("refuses the steps where the second chuck's stretch is said and the machine has a tailstock there, or the far end is free", async () => {
    const host = app();
    await run(host, "machine_set", { ...OVER, axis: AXIS });
    await run(host, "stock_set", { held: "axis", height: 60, sticksOut: 170, tailstock: true, inFarChuck: 20 });
    await run(host, "step_add", { type: "pocket", shapeIds: [0] });
    const errors = async () => (await run(host, "timeline_build")).steps[0].errors.join(" ");
    expect(await errors()).toContain("the machine's settings have a tailstock at the far end");
    await run(host, "stock_set", { tailstock: false });
    expect(await errors()).toContain("its far end is not said to be held");
  });

  it("takes and says how much of the bar the second chuck holds, and builds nothing that cuts until it is said", async () => {
    const host = app();
    await run(host, "machine_set", { ...OVER, axis: { ...AXIS, farEnd: "chuck" } });
    const stock = await run(host, "stock_set", { held: "axis", height: 60, sticksOut: 170, tailstock: true });
    expect(stock.holding).toMatchObject({ farEnd: "chuck", inFarChuck: null, noToolGoes: { tailstock: null, secondChuck: { diameter: 50, beginsAt: null, holds: null } } });
    await run(host, "step_add", { type: "pocket", shapeIds: [0] });
    const errors = async () => (await run(host, "timeline_build")).steps[0].errors.join(" ");
    expect(await errors()).toContain("How much of the bar is in the second chuck is not said");

    const said = await run(host, "stock_set", { inFarChuck: 20 });
    expect(said.holding).toMatchObject({ inFarChuck: 20, noToolGoes: { secondChuck: { beginsAt: 165, holds: 20 } } });
    expect(host.now().project.base.inFarChuck).toBe(20);
    expect(await errors()).not.toContain("second chuck is not said");
    expect((await run(host, "project_get")).holding).toMatchObject({ farEnd: "chuck", inFarChuck: 20 });

    expect((await run(host, "stock_set", { inFarChuck: 170 })).refused).toContain("nothing of it is left between them");
    expect((await run(host, "stock_set", { inFarChuck: -1 })).refused).toContain("0 or more");
    expect(host.now().project.base.inFarChuck).toBe(20);
    await run(host, "stock_set", { inFarChuck: 0 });
    expect(host.now().project.base.inFarChuck).toBe(0);
    await run(host, "stock_set", { inFarChuck: null });
    expect(host.now().project.base).not.toHaveProperty("inFarChuck");
  });

  it("drops the second chuck's stretch on the way to the bed, and takes none there", async () => {
    const host = app();
    await run(host, "stock_set", { held: "axis", height: 60, inFarChuck: 10 });
    await run(host, "stock_set", { held: "bed" });
    expect(host.now().project.base).not.toHaveProperty("inFarChuck");
    expect((await run(host, "stock_set", { inFarChuck: 10 })).refused).toContain("held on the bed");
  });

  it("takes a bar wider than the module is said to take, and says the warning", async () => {
    const host = app();
    const stock = await run(host, "stock_set", { held: "axis" });
    expect(stock.refused).toBeUndefined();
    expect(stock.holding.swingWarning).toContain("The bar sweeps");
    expect((await run(host, "machine_set", { axis: { widestBar: 20 } })).refused).toBeUndefined();
  });
});
