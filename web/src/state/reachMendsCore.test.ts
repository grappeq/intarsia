// The marks and words of the reach beside what the core's own build of the step's file does: a drilled shape that is not symmetric, a
// facing of the whole stock, a hole drilled right through, a bar no step is cut on, and the line under the bar's picture. The sizes are
// made up.

import { describe, expect, it, vi } from "vitest";

// The page's core is a worker: the tests hand in their own.
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Project, Step, Task, Tool } from "../core/types";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject } from "./model";
import { askReach, questionOf, type ReachCore } from "./reachAsked";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);
const wasm = built ? await import("../wasm/inlay_wasm") : null;
wasm?.initSync({ module: readFileSync(wasmFile) });

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const tool = (id: string, more: Partial<Tool>) => ({ id, name: id, kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, length: 50, cutting: [row], ...more }) as unknown as Tool;
const mill = tool("m", { name: "Ø6", fluteLength: 25 });
const drill = tool("d", { name: "Ø5", kind: "drill", diameter: 5, shankDiameter: 5, tipAngle: 118, fluteLength: 30 });

/** A rectangular bar 20 thick, 40 across and 160 long, 30 of it in a chuck. */
function bar(task: object, tools: Tool[], regions: [number, number][][] = [], more: Partial<Project["base"]> = {}): Project {
  const step = { id: "s", name: "Step", material: "hardwood", regionIds: regions.map((_, i) => i + 1), setup: DEFAULT_SETUP, task: task as Task } as unknown as Step;
  return {
    ...newProject("Bar"),
    design: { sourceName: "", width: 160, height: 40, scale: 1, mirror: false, regions: regions.map((outer, i) => ({ id: i + 1, outer, holes: [] })) },
    base: { thickness: 20, material: "hardwood", held: "axis", bar: "rectangular", inChuck: 30, ...more },
    machine: { ...DEFAULT_MACHINE, holderDiameter: 20, holderHeight: 6, spindleDiameter: undefined, spindleLeft: 30, spindleRight: 40, minGrip: 10, axis: { jaws: "none", jawsFace: 44, chuckDiameter: 70, tailstockDiameter: 70, axisBelowTop: 120, backY: -20 } },
    steps: [step],
    tools,
  };
}

const core: ReachCore = {
  cuts: async (p, id) => {
    const said = wasm!.stepCuts(JSON.stringify(p), id);
    return said ? JSON.parse(said) : null;
  },
  reach: async (p, ask) => JSON.parse(wasm!.reachOnBar(JSON.stringify(p), JSON.stringify(ask))),
};
const answer = (p: Project) => askReach(core, (questionOf(p, "s", p.tools, null) as { question: Parameters<typeof askReach>[1] }).question);
/** What Generate refuses the step in; null where the file is made. */
function refusal(p: Project): string | null {
  try {
    wasm!.previewPart(JSON.stringify(p), "s", "pocket").free();
    return null;
  } catch (e) {
    return String(e);
  }
}

/** Its box's middle is at X 44, its centre of area, where it is drilled, at 41. */
const triangle: [number, number][] = [
  [35, 14],
  [53, 20],
  [35, 26],
];
const square = (x: number): [number, number][] => [
  [x, 17],
  [x + 6, 17],
  [x + 6, 23],
  [x, 23],
];

describe.skipIf(!built)("a drilled shape that is not symmetric", () => {
  it("is marked where the build refuses its hole at the centre of area", async () => {
    const p = bar({ type: "drill", depth: 8, toolId: "m" }, [mill], [triangle]);
    expect(refusal(p)).toContain("jaws");
    const got = await answer(p);
    expect(got.said.marked).toEqual([1]);
    expect(got.spots[0].spot).toMatchObject({ from: 35, to: 53 });
  });
});

describe.skipIf(!built)("a facing of the whole stock", () => {
  const face = (depth: number) => bar({ type: "facing", above: 0, depth, margin: 0, pattern: "raster", toolId: "m" }, [tool("m", { name: "Ø6", fluteLength: 8 })]);

  it("says what Generate refuses it in, with nothing to outline", async () => {
    expect(refusal(face(9))).toContain("only 8 mm long");
    const got = await answer(face(9));
    expect(got.said).toMatchObject({ marked: [], whole: true });
    expect(got.said.line).toMatch(/^The facing: .*reaches only 8 mm there\./);
  });

  it("says nothing where it is cut", async () => {
    expect(refusal(face(5))).toBeNull();
    expect((await answer(face(5))).said.line).toBeNull();
  });
});

describe.skipIf(!built)("a hole drilled right through", () => {
  const through = (x: number, bit = drill, more: Partial<Project["base"]> = {}) => bar({ type: "drill", depth: null, toolId: bit.id }, [bit], [square(x)], more);

  it("is not marked for being deeper than the material, which it is built to be", async () => {
    expect(refusal(through(90))).toBeNull();
    const got = await answer(through(90));
    expect(got.said).toEqual({ marked: [], line: null, detail: null });
  });

  it("is still marked beside the jaws", async () => {
    expect(refusal(through(31))).not.toBeNull();
    const got = await answer(through(31));
    expect(got.said.marked).toEqual([1]);
    expect(got.said.line).not.toContain("stock is only");
  });

  it("is still marked where the edges are too short for it", async () => {
    const short = through(90, { ...drill, fluteLength: 15 });
    expect(refusal(short)).toContain("only 15 mm long");
    const got = await answer(short);
    expect(got.said.marked).toEqual([1]);
    expect(got.said.line).toContain("only 15 mm long");
  });

  it("says it is not checked where only the shoulder stands in its way", async () => {
    const shouldered = through(90, { ...drill, shankDiameter: 6, shoulderLength: 20.5, fluteLength: undefined });
    expect(refusal(shouldered)).toContain("as wide as its shank");
    expect((await answer(shouldered)).note).toBe("Through holes are not checked for how far down the shank of Ø5 comes.");
  });
});

describe.skipIf(!built)("a bar no step is cut on", () => {
  it("says so first, with the core's reason, and that the bands are stopped", async () => {
    const p = bar({ type: "drill", depth: 8, toolId: "m" }, [mill], [square(90)], { inChuck: undefined });
    const got = await answer(p);
    expect(got.said.stopped).toBe(true);
    expect(got.said.line).toMatch(/^No step is cut on the 4th axis until this is put right: .*is not said/);
  });
});
