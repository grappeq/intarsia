// What an agent is told in places after a turn over, in the drawing's frame as its shapes are, and what every answer says when the
// core cannot tell the sides. The core is a stand-in that gives each step's rotation as the real one does and builds with tabs.

import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ failing: false, tabs: [] as { outline: number[][]; at: number[]; placed: boolean }[], timeline: null as unknown, relief: [] as unknown[] }));

const BUILT = () => ({ fileName: "p.nc", gcode: "", stock: { width: 100, height: 80, thickness: 4 }, stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, perTool: [] }, before: [], warnings: [], notes: [], narrow: [], cuttable: [], tabs: mocks.tabs });

/** The rotation of each step as the core numbers it: every turn that is not suppressed turns it, about its line. */
function sidesOf(project: { steps: { id: string; suppressed?: boolean; task: { type: string; about?: string } }[] }) {
  let m = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
  let stretch = 0;
  return project.steps.map((s) => {
    const turn = s.task.type === "turn" && !s.suppressed;
    if (turn) {
      stretch++;
      const r = s.task.about === "x" ? [1, -1, -1] : [-1, 1, -1];
      m = m.map((row, i) => row.map((v) => r[i] * v));
    }
    return { stepId: s.id, side: stretch + 1, sideName: `side ${stretch + 1}`, face: "top", stretch, lie: stretch ? "turned over" : null, rotation: m.map((row) => [...row]), ...(turn ? { turn: "turned over" } : {}) };
  });
}

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string) =>
      method === "previewPart" ? Promise.resolve({ built: BUILT(), problems: [], checks: [] }) : method === "stockTimeline" ? Promise.resolve(mocks.timeline) : Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string, project: Parameters<typeof sidesOf>[0]) => {
      if (method === "stepSides") return mocks.failing ? Promise.reject(new Error("the core is busy")) : Promise.resolve(sidesOf(project));
      if (method === "modelMapsLacking" || method === "buildPartsLacking") return Promise.resolve([]);
      if (method === "projectToFile") return Promise.resolve("{}");
      return Promise.reject(new Error("no core in a test"));
    },
  },
}));
vi.mock("./render", async (original) => ({
  ...(await original<typeof import("./render")>()),
  reliefPng: (relief: unknown) => {
    mocks.relief.push(relief);
    return { data: "PNG", width: 10, height: 10, lowest: -2, highest: 0, through: false };
  },
}));

import type { Design, Project, Step, StockTimeline, Tool } from "../core/types";
import { DEFAULT_SETUP, newStep } from "../state/model";
import { initial, reducer, type Action, type AppState, type Output } from "../state/store";
import { turnStep } from "../state/turn";
import { runCommand } from "./commands";
import type { Host } from "./host";
import { belowHeights } from "./turn";

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const endMill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, cutting: [row] } as unknown as Tool;
const design: Design = { sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] };
const pocket = (id: string): Step => {
  const step = newStep("pocket", [0], [], DEFAULT_SETUP);
  return { ...step, id, name: id, task: { ...step.task, clearingToolIds: ["m"] } } as Step;
};

function app(steps: Step[]) {
  let state: AppState = { ...initial, ready: true, tools: [endMill], project: { ...initial.project, design, base: { ...initial.project.base, thickness: 4 }, steps } as Project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
const run = async (host: Host, name: string, input: Record<string, unknown> = {}) => {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
};
const after = (about: "x" | "y") => [pocket("a"), { ...turnStep([]), id: "t", task: { type: "turn", about, angle: 180 } } as Step, pocket("b")];

beforeEach(() => {
  mocks.failing = false;
  mocks.relief.length = 0;
  mocks.tabs = [{ outline: [], at: [30, 10], placed: true }, { outline: [], at: [20, 25], placed: false }];
});

describe("step_build after a turn", () => {
  it("gives the tabs where the shapes are: about Y, x is the stock's width less x", async () => {
    const got = await run(app(after("y")), "step_build", { id: "b" });
    expect(got.parts.pocket.tabs).toEqual([{ x: 70, y: 10, placed: true }, { x: 80, y: 25, placed: false }]);
  });

  it("about X, y is the stock's depth less y", async () => {
    const got = await run(app(after("x")), "step_build", { id: "b" });
    expect(got.parts.pocket.tabs).toEqual([{ x: 30, y: 70, placed: true }, { x: 20, y: 55, placed: false }]);
  });

  it("about X and then about Y, both, and about Y twice, none", async () => {
    const both = await run(app([...after("x").slice(0, 2), { ...turnStep([]), id: "t2" } as Step, pocket("b")]), "step_build", { id: "b" });
    expect(both.parts.pocket.tabs[0]).toEqual({ x: 70, y: 70, placed: true });
    const twice = await run(app([pocket("a"), { ...turnStep([]), id: "t" }, { ...turnStep([]), id: "t2" }, pocket("b")]), "step_build", { id: "b" });
    expect(twice.parts.pocket.tabs[0]).toEqual({ x: 30, y: 10, placed: true });
  });

  it("gives them as built for a step before the turn, and for a list with no turn", async () => {
    expect((await run(app(after("y")), "step_build", { id: "a" })).parts.pocket.tabs[0]).toEqual({ x: 30, y: 10, placed: true });
    const plain = await run(app([pocket("a")]), "step_build", { id: "a" });
    expect(plain.parts.pocket.tabs[0]).toEqual({ x: 30, y: 10, placed: true });
    expect(plain).not.toHaveProperty("sidesError");
  });

  it("leaves the tabs out, and says why, where the core cannot tell how the material lies", async () => {
    mocks.failing = true;
    const got = await run(app(after("y")), "step_build", { id: "b" });
    expect(got.sidesError).toBe("the core is busy");
    expect(got.parts.pocket).not.toHaveProperty("tabs");
    expect(got.step).not.toHaveProperty("side");
  });
});

describe("project_get after a turn", () => {
  const made = async (host: Host & { now(): AppState }) => {
    const output = { stepId: "b", project: host.now().project, parts: { pocket: { built: BUILT() } }, errors: [], fit: null, fitErrors: [] } as unknown as Output;
    await host.apply({ type: "setOutput", output });
  };

  it("gives tabsLeft where the shapes are", async () => {
    const host = app(after("y"));
    await made(host);
    const got = await run(host, "project_get");
    expect(got.steps[2].tabsLeft).toEqual([{ file: "pocket", x: 70, y: 10, placed: true }, { file: "pocket", x: 80, y: 25, placed: false }]);
  });

  it("leaves tabsLeft out, and says why, where the core cannot tell the sides", async () => {
    const host = app(after("y"));
    await made(host);
    mocks.failing = true;
    const got = await run(host, "project_get");
    expect(got.sidesError).toBe("the core is busy");
    expect(got.steps[2]).not.toHaveProperty("tabsLeft");
  });
});

describe("a core that cannot tell the sides, said the same way by every answer", () => {
  const cells = new Float32Array(6);
  const snap = { heights: cells, owners: new Uint8Array(6), unders: cells, floors: cells, underside: new Float32Array(6).fill(-4) };
  const timeline = (ids: string[]): StockTimeline =>
    ({
      cell: 1, nx: 3, ny: 2, simulatedCell: 1, thickness: 4, glued: [], parts: [],
      files: [{ stepIds: ids, built: BUILT(), complete: true, errors: [], problems: [] }],
      snapshots: [snap, snap, snap, snap],
      steps: ids.map((stepId) => ({ stepId, byHand: false, file: 0, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: BUILT().stats, path: new Float32Array() })),
    }) as unknown as StockTimeline;

  it("project_get, step_add, step_update, step_build, timeline_build, gcode_export and stock_render from below", async () => {
    mocks.timeline = timeline(["a", "t", "b"]);
    mocks.failing = true;
    const host = app(after("y"));
    const all: Record<string, Record<string, any>> = {
      project_get: await run(host, "project_get"),
      step_add: await run(host, "step_add", { type: "turn" }),
      step_update: await run(host, "step_update", { id: "t", name: "Flip" }),
      step_build: await run(host, "step_build", { id: "b" }),
      timeline_build: await run(host, "timeline_build"),
      gcode_export: await run(host, "gcode_export", {}),
      stock_render: await run(host, "stock_render", { from: "below", at: 3 }),
    };
    for (const [name, said] of Object.entries(all)) expect([name, said.sidesError ?? said.refused]).toEqual([name, "the core is busy"]);
  });

  it("says nothing of it where all is well", async () => {
    mocks.timeline = timeline(["a", "t", "b"]);
    const host = app(after("y"));
    for (const name of ["project_get", "step_update", "step_build", "timeline_build"])
      expect(await run(host, name, name === "step_update" ? { id: "t", name: "Flip" } : name === "step_build" ? { id: "b" } : {})).not.toHaveProperty("sidesError");
  });
});

describe("stock_render from below shows what is open right through", () => {
  it("as open: a cell whose top is cut down to its underside, drawn as through, left and right as seen from below", () => {
    // 3 x 2 cells, 4 thick. Underside cut 1 up in the first cell and 3 up in the second; the top cut to 3 deep in the second.
    const underside = Float32Array.from([-3, -1, -4, -4, -4, -4]);
    const heights = Float32Array.from([0, -3, 0, 0, 0, 0]);
    const seen = belowHeights({ underside, heights }, 3, 2, 4);
    expect("heights" in seen && Array.from(seen.heights)).toEqual([0, -4, -1, 0, 0, 0]);
    expect("open" in seen && seen.open).toBe(1);
  });

  it("not as open where the heights are not there, as before", () => {
    const seen = belowHeights({ underside: Float32Array.from([-3, -1, -4, -4, -4, -4]) }, 3, 2, 4);
    expect("heights" in seen && Array.from(seen.heights)).toEqual([0, -3, -1, 0, 0, 0]);
    expect("open" in seen && seen.open).toBe(0);
  });

  it("says what it shows", async () => {
    mocks.timeline = {
      cell: 1, nx: 3, ny: 2, simulatedCell: 1, thickness: 4, glued: [], parts: [], files: [],
      snapshots: [0, 1, 2, 3].map(() => ({ heights: new Float32Array(6), owners: new Uint8Array(6), unders: new Float32Array(6), floors: new Float32Array(6), underside: new Float32Array(6).fill(-4) })),
      steps: ["a", "t", "b"].map((stepId) => ({ stepId, byHand: false, file: null, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array() })),
    } as unknown as StockTimeline;
    const got = await run(app(after("y")), "stock_render", { from: "below" });
    expect(got.shows).toContain("the cuts of the face now down");
    expect(got.shows).toContain("open right through");
  });
});
