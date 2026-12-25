// The question the bands of the reach ask and its answer, with the core's own for a step on a round bar. The sizes are made up.

import { describe, expect, it, vi } from "vitest";

// The page's core is a worker: the tests hand in their own.
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

import type { Project, ReachAsk, Step, Tool } from "../core/types";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject } from "./model";
import { askReach, questionOf, type ReachCore } from "./reachAsked";
import { reachAsk } from "./reachBit";

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const mill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, length: 26, cutting: [row] } as unknown as Tool;
const small = { ...mill, id: "n", name: "Ø3", diameter: 3, shankDiameter: 3 } as Tool;

const rect = (id: number, x0: number, x1: number) => ({ id, outer: [[x0, 15], [x1, 15], [x1, 25], [x0, 25]] as [number, number][], holes: [] });

/** A round bar 40 across and 160 long, 15 of it in a chuck that sweeps 70; shape 1 in the middle, shape 2 beside the jaws. The bit reaches 15 in the middle and 5 beside them. */
function project(base: Partial<Project["base"]> = {}, depth = 12): Project {
  const step = { id: "s", name: "Pocket", material: "hardwood", regionIds: [1, 2], setup: { ...DEFAULT_SETUP, safeHeight: 9 }, task: { type: "pocket", depth, startDepth: 0, pattern: "offset", clearingToolIds: ["m", "n"], rest: false } } as unknown as Step;
  const turn = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: 180 } } as unknown as Step;
  return {
    ...newProject("Bar"),
    design: { sourceName: "", width: 160, height: 40, scale: 1, mirror: false, regions: [rect(1, 90, 110), rect(2, 30, 44)] },
    base: { thickness: 40, material: "hardwood", held: "axis", bar: "round", inChuck: 15, ...base },
    machine: { ...DEFAULT_MACHINE, holderDiameter: 20, holderHeight: 6, spindleDiameter: undefined, spindleLeft: 30, spindleRight: 40, minGrip: 10, axis: { jaws: "none", jawsFace: 44, chuckDiameter: 70, tailstockDiameter: 70, axisBelowTop: 120, backY: -20 } },
    steps: [turn, step],
    tools: [mill, small],
  };
}

describe("the question", () => {
  it("says a step is to be open, one that cuts, and has its tool", () => {
    expect(questionOf(project(), null, [mill], null)).toEqual({ words: "Open a step to see how deep its bit reaches." });
    expect(questionOf(project(), "t", [mill], null)).toEqual({ words: "This step cuts nothing: open one that does." });
    const bare = { ...project(), tools: [] };
    expect(questionOf(bare, "s", [], null)).toEqual({ words: "Choose the step's tool to see how deep it reaches." });
  });

  it("is of the step's first tool, or the one chosen, at the angle the bar is at", () => {
    expect(questionOf(project(), "s", [mill, small], null)).toMatchObject({ question: { tool: { id: "m" }, angle: 180 }, tools: [{ id: "m" }, { id: "n" }] });
    expect(questionOf(project(), "s", [mill, small], "n")).toMatchObject({ question: { tool: { id: "n" } } });
  });
});

describe("what the bands ask", () => {
  it("is what the bar's picture asks, with the shapes' places added", async () => {
    const of = project();
    const { question } = questionOf(of, "s", [mill], null) as { question: Parameters<typeof askReach>[1] };
    let asked: ReachAsk | undefined;
    await askReach({ cuts: async () => null, reach: async (_, ask) => ((asked = ask), null) }, question);
    const { spots, ...rest } = asked!;
    expect(spots).toBeUndefined();
    expect(rest).toEqual(reachAsk(of, mill, 1));
  });
});

describe("an answer that cannot be had", () => {
  const question = () => (questionOf(project(), "s", [mill], null) as { question: Parameters<typeof askReach>[1] }).question;

  it("says the core's words where it fails, without bands", async () => {
    const core: ReachCore = { cuts: async () => null, reach: async () => Promise.reject(new Error("Internal error: bad project data (No bar.)")) };
    expect(await askReach(core, question())).toMatchObject({ reach: null, said: { marked: [], line: "No bar." } });
  });

  it("says the shapes are not checked where the step's cuts are refused", async () => {
    const reach = { refused: null, axisDepth: 20, stickOut: 30, least: 0, most: 30, toTheAxis: null, cuttingLength: null, stretches: [], spots: [] };
    const core: ReachCore = { cuts: async () => ({ refused: ["A step is refused: why."] }), reach: async () => reach };
    expect((await askReach(core, question())).said).toMatchObject({ line: "Shapes are not checked: A step is refused.", detail: "A step is refused: why." });
  });
});

describe.skipIf(!built)("the answer of the core", () => {
  const core = async (): Promise<ReachCore> => {
    const wasm = await import("../wasm/inlay_wasm");
    wasm.initSync({ module: readFileSync(wasmFile) });
    return {
      cuts: async (p, id) => {
        const said = wasm.stepCuts(JSON.stringify(p), id);
        return said ? JSON.parse(said) : null;
      },
      reach: async (p, ask) => JSON.parse(wasm.reachOnBar(JSON.stringify(p), JSON.stringify(ask))),
    };
  };
  const answer = async (p: Project) => askReach(await core(), (questionOf(p, "s", [mill], null) as { question: Parameters<typeof askReach>[1] }).question);

  it("marks the shape too deep by the jaws and leaves the one in the middle, with the stick-out said", async () => {
    const got = await answer(project());
    expect(got.spots.map((s) => [s.shape, s.spot.from, s.spot.to, s.spot.depth])).toEqual([[1, 93, 107, 12], [2, 33, 41, 12]]);
    expect(got.reach?.stretches.length).toBeGreaterThan(1);
    expect(got.said.marked).toEqual([2]);
    expect(got.said.line).toMatch(/^Shape 2: .*Ø6.* It needs [\d.]+ mm out; this bit can be 16 at most\.$/);
  });

  it("marks none where the step is shallow enough", async () => {
    expect((await answer(project({}, 4))).said.marked).toEqual([]);
  });

  it("says the jaws' tick and marks nothing where the jaws are not checked", async () => {
    const p = project();
    const jaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }, { wide: 9, out: 5 }], thick: 10 };
    p.machine = { ...p.machine, axis: { ...p.machine.axis, jaws } };
    const got = await answer(p);
    expect(got.said.marked).toEqual([]);
    expect(got.said.line).toContain("not checked");
    expect(got.reach?.stretches.length).toBeGreaterThan(0);
  });

  it("says the core's line where no step is cut on the bar", async () => {
    const got = await answer(project({ inChuck: undefined }));
    expect(got.said.marked).toEqual([]);
    expect(got.said.line).toContain("is not said");
  });
});
