// An agent asks how deep a tool reaches along a bar on the 4th axis: the core's own answer, and its words. The sizes are made up.

import { describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

type Wasm = typeof import("../wasm/inlay_wasm");
const mocks = vi.hoisted(() => ({ wasm: null as null | Wasm }));

vi.mock("../core/client", () => ({
  core: {
    call: async (method: string, ...args: any[]): Promise<any> => {
      const [project, ask] = args.map((arg) => JSON.stringify(arg));
      if (method === "reachOnBar") return JSON.parse(mocks.wasm!.reachOnBar(project, ask));
      throw new Error(`no ${method} in a test`);
    },
  },
}));

if (built) {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
}

import type { Project, Step, Tool } from "../core/types";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject } from "../state/model";
import { askReach, questionOf } from "../state/reachAsked";
import { initial, reducer, type Action } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const mill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, length: 40, cutting: [row] } as unknown as Tool;

/** A round bar 40 across and 160 long, 15 of it in a chuck that sweeps 70, with a step at 90. */
function host(base: Partial<Project["base"]> = {}, tool: Partial<Tool> = {}, own: Partial<Step> = {}): Host {
  const step = { id: "s", name: "Pocket", material: "hardwood", regionIds: [], setup: { ...DEFAULT_SETUP, safeHeight: 9 }, task: { type: "pocket", depth: 3, startDepth: 0, pattern: "offset", clearingToolIds: ["m"], rest: false }, ...own } as unknown as Step;
  const turn = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: 90 } } as unknown as Step;
  const project: Project = {
    ...newProject("Bar"),
    design: { sourceName: "", width: 160, height: 40, scale: 1, mirror: false, regions: [] },
    base: { thickness: 40, material: "hardwood", held: "axis", bar: "round", inChuck: 15, ...base },
    machine: { ...DEFAULT_MACHINE, holderDiameter: 20, holderHeight: 6, spindleDiameter: undefined, spindleLeft: 30, spindleRight: 40, minGrip: 10, axis: { jaws: "none", jawsFace: 44, chuckDiameter: 70, tailstockDiameter: 70, axisBelowTop: 120, backY: -20 } },
    steps: [turn, step],
  };
  let state = { ...initial, ready: true, tools: [{ ...mill, ...tool }], machine: project.machine, defaults: DEFAULT_SETUP, project };
  return { state: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
}

const asked = (input: Record<string, unknown>, at = host()): Promise<any> => runCommand("bar_reach", input, at);

describe.skipIf(!built)("bar_reach", () => {
  it("answers the stretches along the bar, the stick-out for the axis and the line of a cut", async () => {
    const got = await asked({ toolId: "m", spots: [{ from: 40, to: 42, depth: 4 }, { from: 40, depth: 12 }, { from: 100, depth: 12 }, { from: 20, depth: 1 }] });
    // Its bit can stick out 30: the housing 36 over the tip and 2 over the 35 the chuck sweeps, 19 + 1 over the bar.
    expect(got).toMatchObject({ toolId: "m", angle: 0, refused: null, axisDepth: 20, stickOut: 30, most: 30, toTheAxis: 31 });
    expect(got.stretches.map((s: any) => [s.from, s.to, s.deepest])).toEqual([[15, 27, null], [27, 46.999, 19], [46.999, 160, 20]]);
    expect(got.stretches[0].why).toContain("the chuck's jaws: no move goes");
    expect(got.spots.map((s: any) => [s.stickOut, s.refused.length])).toEqual([[15, 0], [23, 0], [13, 0], [null, 1]]);
  });

  it("takes a step's tool, angle and safe height, and a stick-out of its own", async () => {
    expect(await asked({ stepId: "s", stickOut: 20 })).toMatchObject({ toolId: "m", angle: 90, stickOut: 20, most: 30, stretches: [{}, { deepest: 9 }, { deepest: 19 }] });
    expect((await asked({ toolId: "m", stickOut: 31 })).refused).toBe('"Ø6" cannot stick out 31 mm in a file on this bar: from 0 to 30 mm.');
  });

  it("tells how deep the tool cuts apart from how deep it reaches, and refuses a cut past its edges", async () => {
    const unknown = await asked({ toolId: "m" });
    expect(unknown.cuttingLength).toBeNull();
    expect(unknown.stretches.map((s: any) => [s.deepest, s.cuts, s.boundBy])).toEqual([[null, null, null], [19, 19, "housing"], [20, 20, "axis"]]);
    const got = await asked({ toolId: "m", spots: [{ from: 100, depth: 9 }, { from: 100, depth: 12 }] }, host({}, { fluteLength: 9.5 }));
    expect(got.cuttingLength).toBe(9.5);
    expect(got.stretches.map((s: any) => [s.deepest, s.cuts, s.boundBy])).toEqual([[null, null, null], [19, 9.5, "cuttingLength"], [20, 9.5, "cuttingLength"]]);
    expect(got.spots.map((s: any) => s.refused)).toEqual([[], ['The cut goes 12 mm deep, but "Ø6" reaches only 9.5 mm there: the material beside it stands from 0 mm.']]);
  });

  it("takes where a cut lies across the bar", async () => {
    // Its edges, 9.5 long, count from the round bar's own surface: 32 from the front and more it is under 20 - 14.3 of the crown.
    const at = host({}, { fluteLength: 9.5 });
    const got = await asked({ toolId: "m", spots: [{ from: 100, across: [35, 36], depth: 12 }, { from: 100, across: [19, 21], depth: 12 }] }, at);
    expect(got.spots.map((s: any) => s.refused.length)).toEqual([0, 1]);
  });

  it("takes how deep a step goes at a time from what it changes of the tool's row", async () => {
    // Wider than its collet of 20 the bit goes into its cut with it: a pass and 1 are asked.
    const wide: Partial<Tool> = { diameter: 30 };
    const spots = [{ from: 100, depth: 6 }];
    expect((await asked({ stepId: "s", spots }, host({}, wide))).spots[0].stickOut).toBe(2);
    expect((await asked({ stepId: "s", spots }, host({}, wide, { cutOverrides: { m: { stepdown: 4 } } }))).spots[0].stickOut).toBe(5);
  });

  it("gives a drilling's holes for the tool asked, the same as the page asks and marks from", async () => {
    const at = host({}, {}, { regionIds: [1], task: { type: "drill", depth: null, toolId: "m" } as never });
    const project = at.state().project;
    project.design = { ...project.design!, regions: [{ id: 1, outer: [[30, 10], [36, 10], [36, 16], [30, 16]], holes: [] }] };
    project.steps[0].task = { type: "turn", to: 180 } as never;
    const got = await asked({ stepId: "s", angle: 0 }, at);
    // At the step's own angle, whatever was asked, and right through.
    expect(got.holes).toMatchObject([{ shape: 1, from: 33, across: 27, through: true, uncutBar: expect.any(Boolean) }]);
    expect(got.holes[0].refused.length).toBeGreaterThan(0);
    expect(got.holesRefused).toEqual([]);
    const core = { cuts: async () => null, reach: async (p: Project, ask: any) => JSON.parse(mocks.wasm!.reachOnBar(JSON.stringify(p), JSON.stringify(ask))) };
    const page = await askReach(core, (questionOf(project, "s", [mill], null) as { question: Parameters<typeof askReach>[1] }).question);
    expect(page.reach?.holes).toEqual(got.holes);
    expect(page.said.detail).toContain(got.holes[0].refused.join(" "));
    // A step that is no drilling has no holes.
    expect(await asked({ stepId: "s" })).not.toHaveProperty("holes");
  });

  it("takes a spot that says it goes through", async () => {
    const drill: Partial<Tool> = { kind: "drill", name: "Ø5", diameter: 5, shankDiameter: 5, tipAngle: 118 };
    const got = await asked({ toolId: "m", spots: [{ from: 100, depth: 42 }, { from: 100, depth: 42, through: true }] }, host({}, drill));
    expect(got.spots[0].refused.join(" ")).toContain("stock is only");
    expect(got.spots[1].refused.join(" ")).not.toContain("stock is only");
  });

  it("refuses the bed, no tool and no step, in words", async () => {
    await expect(asked({ toolId: "m" }, host({ held: undefined, bar: undefined, inChuck: undefined }))).rejects.toThrow("held on the bed");
    await expect(asked({})).rejects.toThrow("Say which tool");
    await expect(asked({ toolId: "x" })).rejects.toThrow('There is no tool "x"');
    await expect(asked({ stepId: "x" })).rejects.toThrow('There is no step "x"');
    await expect(asked({ stepId: "t" })).rejects.toThrow("Say which tool");
  });
});
