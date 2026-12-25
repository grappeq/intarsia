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
import { initial, reducer, type Action } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const mill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, length: 40, cutting: [row] } as unknown as Tool;

/** A round bar 40 across and 160 long, 15 of it in a chuck that sweeps 70, with a step at 90. */
function host(base: Partial<Project["base"]> = {}): Host {
  const step = { id: "s", name: "Pocket", material: "hardwood", regionIds: [], setup: { ...DEFAULT_SETUP, safeHeight: 9 }, task: { type: "pocket", depth: 3, startDepth: 0, pattern: "offset", clearingToolIds: ["m"], rest: false } } as unknown as Step;
  const turn = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: 90 } } as unknown as Step;
  const project: Project = {
    ...newProject("Bar"),
    design: { sourceName: "", width: 160, height: 40, scale: 1, mirror: false, regions: [] },
    base: { thickness: 40, material: "hardwood", held: "axis", bar: "round", inChuck: 15, ...base },
    machine: { ...DEFAULT_MACHINE, holderDiameter: 20, holderHeight: 6, spindleDiameter: undefined, spindleLeft: 30, spindleRight: 40, minGrip: 10, axis: { chuckDiameter: 70, axisBelowTop: 120, backY: -20 } },
    steps: [turn, step],
  };
  let state = { ...initial, ready: true, tools: [mill], machine: project.machine, defaults: DEFAULT_SETUP, project };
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

  it("refuses the bed, no tool and no step, in words", async () => {
    await expect(asked({ toolId: "m" }, host({ held: undefined, bar: undefined, inChuck: undefined }))).rejects.toThrow("held on the bed");
    await expect(asked({})).rejects.toThrow("Say which tool");
    await expect(asked({ toolId: "x" })).rejects.toThrow('There is no tool "x"');
    await expect(asked({ stepId: "x" })).rejects.toThrow('There is no step "x"');
    await expect(asked({ stepId: "t" })).rejects.toThrow("Say which tool");
  });
});
