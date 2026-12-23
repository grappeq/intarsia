// An agent turning the material over: step_add and step_update for the turn, step_settings, step_move, step_remove, the sides in
// project_get, timeline_build and gcode_export's files, and stock_render from below. No window and no core are needed: the core is a
// stand-in that numbers the sides as the real one does (a turn that is not suppressed makes the next side).

import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ result: null as unknown, relief: [] as unknown[], asked: [] as string[] }));

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string) => (method === "stockTimeline" ? Promise.resolve(mocks.result) : Promise.reject(new Error("no core in a test"))),
    cancel: () => undefined,
    call: (method: string, project: { steps: { id: string; suppressed?: boolean; task: { type: string; about?: string } }[] }) => {
      mocks.asked.push(method);
      if (method === "projectToFile") return Promise.resolve("{}");
      if (method === "stepSides") {
        let stretch = 0;
        let lie: string | null = null;
        return Promise.resolve(
          project.steps.map((s) => {
            const turn = s.task.type === "turn" && !s.suppressed;
            if (turn) {
              stretch++;
              lie = `turned over about ${s.task.about!.toUpperCase()}: the left edge is now on the right`;
            }
            return { stepId: s.id, side: stretch + 1, sideName: `side ${stretch + 1}`, face: "top", stretch, lie, rotation: [], ...(turn ? { turn: `turned over about ${s.task.about!.toUpperCase()}` } : {}) };
          }),
        );
      }
      return Promise.reject(new Error("no core in a test"));
    },
  },
}));

// No canvas in a test: the picture is asked for, and what it was given is kept.
vi.mock("./render", async (original) => ({
  ...(await original<typeof import("./render")>()),
  reliefPng: (relief: unknown) => {
    mocks.relief.push(relief);
    return { data: "PNG", width: 10, height: 10, lowest: -2, highest: 0, through: false };
  },
}));

import type { Design, Project, Step, StockTimeline } from "../core/types";
import { DEFAULT_SETUP, newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { turnStep } from "../state/turn";
import { runCommand } from "./commands";
import type { Host } from "./host";
import { belowHeights, fileSide, turnsBetween } from "./turn";

const design: Design = { sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] };

function app(steps: Step[] = [{ ...newStep("pocket", [0], [], DEFAULT_SETUP), id: "p1", name: "Pocket" }]) {
  let state: AppState = { ...initial, ready: true, project: { ...initial.project, design, steps } as Project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
const names = (host: { now(): AppState }) => host.now().project.steps.map((s) => s.name);

async function run(host: Host, name: string, input: Record<string, unknown> = {}): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}
beforeEach(() => {
  mocks.relief.length = 0;
  mocks.asked.length = 0;
});

describe("step_add for a turn", () => {
  it("adds what the page's button adds: at the end, about Y, no file, no tool, no inlay", async () => {
    const host = app();
    const said = await run(host, "step_add", { type: "turn" });
    const added = host.now().project.steps[1];
    const button = turnStep(host.now().project.steps.slice(0, 1));
    expect(added.task).toEqual(button.task);
    expect(added.name).toBe(button.name);
    expect(added.regionIds).toEqual([]);
    expect(added.task).toEqual({ type: "turn", about: "y", angle: 180 });
    expect(said.step).toMatchObject({ type: "turn", kind: "by hand", name: "Turn over", missing: null, tools: [], shapeIds: [] });
    expect(host.now().activeStepId).toBe(added.id);
  });

  it("takes the line it is about, a name and a place", async () => {
    const host = app();
    await run(host, "step_add", { type: "turn", task: { about: "x", angle: 180 }, name: "Flip", after: "p1" });
    await run(host, "step_add", { type: "turn", after: "p1" });
    expect(names(host)).toEqual(["Pocket", "Turn over", "Flip"]);
    expect(host.now().project.steps[2].task).toMatchObject({ about: "x" });
  });

  it("names a second one as the button does", async () => {
    const host = app();
    await run(host, "step_add", { type: "turn" });
    await run(host, "step_add", { type: "turn" });
    expect(names(host)).toEqual(["Pocket", "Turn over", "Turn over 2"]);
  });

  it("refuses an angle that is no quarter, a line that is no axis and a setting it has not, in words", async () => {
    const host = app();
    expect((await run(host, "step_add", { type: "turn", task: { angle: 45 } })).refused).toBe("A move of a turn is by 90, 180 or 270 degrees: 45 is none of them.");
    expect((await run(host, "step_add", { type: "turn", task: { about: "up" } })).refused).toContain('about "x", "y" or "z"');
    expect((await run(host, "step_add", { type: "turn", task: { depth: 3 } })).refused).toBe("task.depth is not a setting of a turn. It has: about, angle, moves, up, front, to.");
    expect(host.now().project.steps).toHaveLength(1);
  });

  it("refuses shapes, tools, a setup, an inlay and the rest it has no use for", async () => {
    const host = app();
    expect((await run(host, "step_add", { type: "turn", shapeIds: [0] })).refused).toBe("A turn over is done by hand: it has no shapes. Leave shapeIds out.");
    expect((await run(host, "step_add", { type: "turn", setup: { safeHeight: 3 } })).refused).toBe("A turn over has no setup settings: it is done by hand.");
    expect((await run(host, "step_add", { type: "turn", forInlay: "p1" })).refused).toBe("A turn over is not for an inlay: leave forInlay out.");
    expect((await run(host, "step_add", { type: "turn", material: "oak" })).refused).toContain("has no material");
    expect((await run(host, "step_add", { type: "turn", rowProfiles: {} })).refused).toContain("rowProfiles is not something this command takes");
    expect(host.now().project.steps).toHaveLength(1);
  });
});

describe("step_update for a turn", () => {
  const withTurn = async () => {
    const host = app();
    const said = await run(host, "step_add", { type: "turn" });
    return { host, id: said.step.id as string };
  };

  it("changes the line, renames it and suppresses it", async () => {
    const { host, id } = await withTurn();
    const said = await run(host, "step_update", { id, task: { about: "x" }, name: "Flip", suppressed: true });
    expect(said.step).toMatchObject({ name: "Flip", suppressed: true, task: { type: "turn", about: "x", angle: 180 } });
    expect(host.now().project.steps[1].task).toEqual({ type: "turn", about: "x", angle: 180 });
  });

  it("refuses what step_add refuses", async () => {
    const { host, id } = await withTurn();
    expect((await run(host, "step_update", { id, task: { angle: 45 } })).refused).toContain("90, 180 or 270");
    expect((await run(host, "step_update", { id, task: { about: "up" } })).refused).toContain('about "x", "y" or "z"');
    expect((await run(host, "step_update", { id, setup: { safeHeight: 3 } })).refused).toBe("A turn over has no setup settings: it is done by hand.");
    expect((await run(host, "step_update", { id, shapeIds: [0] })).refused).toContain("no shapes");
    expect((await run(host, "step_update", { id, color: "#ff0000" })).refused).toContain("has no color");
    expect(host.now().project.steps[1].task).toEqual({ type: "turn", about: "y", angle: 180 });
  });
});

describe("step_settings, step_move and step_remove", () => {
  it("names the turn and its two settings", async () => {
    const said = await run(app(), "step_settings", { type: "turn" });
    expect(said.types).toHaveLength(1);
    expect(said.types[0]).toMatchObject({ type: "turn", what: "Turn over", defaults: { type: "turn", about: "y", angle: 180 }, optional: ["moves", "up", "front", "to"], setupUsed: "Nothing: a turn has no setup." });
    expect(Object.keys(said.types[0].settings)).toEqual(["about", "angle", "moves", "up", "front", "to"]);
    expect(said.types[0].note).toContain("turned by hand");
    // And it is among the types when none is asked for.
    expect((await run(app(), "step_settings")).types.map((t: { type: string }) => t.type)).toContain("turn");
  });

  it("moves a turn, which changes the sides, and removes it", async () => {
    const host = app();
    await run(host, "step_add", { type: "pocket", shapeIds: [0], name: "Second" });
    const turn = (await run(host, "step_add", { type: "turn", after: "p1" })).step.id;
    expect(names(host)).toEqual(["Pocket", "Turn over", "Second"]);
    let got = await run(host, "project_get");
    expect(got.steps.map((s: { side: number }) => s.side)).toEqual([1, 2, 2]);
    await run(host, "step_move", { id: turn, index: 2 });
    expect(names(host)).toEqual(["Pocket", "Second", "Turn over"]);
    got = await run(host, "project_get");
    expect(got.steps.map((s: { side: number }) => s.side)).toEqual([1, 1, 2]);
    expect((await run(host, "step_remove", { id: turn })).removed).toEqual([{ id: turn, name: "Turn over" }]);
    expect(names(host)).toEqual(["Pocket", "Second"]);
  });

  it("is not built, as any step done by hand", async () => {
    const host = app();
    const id = (await run(host, "step_add", { type: "turn" })).step.id;
    expect((await run(host, "step_build", { id })).refused).toBe('"Turn over" is done by hand: it has no file.');
  });
});

describe("project_get and the sides", () => {
  it("says nothing of sides for a list with no turn, and does not ask the core", async () => {
    const got = await run(app(), "project_get");
    expect(got.sides).toBeUndefined();
    expect("side" in got.steps[0]).toBe(false);
    expect(mocks.asked).not.toContain("stepSides");
  });

  it("says nothing of sides while every turn is suppressed", async () => {
    const host = app([{ ...turnStep([]), id: "t", suppressed: true }, { ...newStep("pocket", [0], [], DEFAULT_SETUP), id: "p1", name: "Pocket" }]);
    const got = await run(host, "project_get");
    expect(got.sides).toBeUndefined();
    expect("side" in got.steps[1]).toBe(false);
  });

  it("gives each step its side, a turn itself in words, and how the material lies for each side", async () => {
    const host = app();
    await run(host, "step_add", { type: "turn", task: { about: "x" } });
    await run(host, "step_add", { type: "pocket", shapeIds: [0], name: "Back" });
    await run(host, "step_add", { type: "turn" });
    const got = await run(host, "project_get");
    expect(got.steps.map((s: { side: number }) => s.side)).toEqual([1, 2, 2, 3]);
    expect(got.steps.map((s: { sideName: string }) => s.sideName)).toEqual(["Side 1", "Side 2", "Side 2", "Side 3"]);
    expect(got.steps[1].turn).toBe("turned over about X");
    expect(got.steps[0].turn).toBeUndefined();
    expect(got.sides.map((s: { name: string }) => s.name)).toEqual(["Side 1", "Side 2", "Side 3"]);
    expect(got.sides[0].lie).toBe("as laid down");
    expect(got.sides[1].lie).toContain("turned over about X");
  });

  it("tells a core that cannot say, and goes on without sides", async () => {
    const host = app();
    await run(host, "step_add", { type: "turn" });
    const failing = vi.spyOn((await import("../core/client")).core, "call").mockRejectedValue(new Error("the core is busy"));
    const got = await run(host, "project_get");
    failing.mockRestore();
    expect(got.sidesError).toBe("the core is busy");
    expect(got.steps).toHaveLength(2);
    expect("side" in got.steps[1]).toBe(false);
  });

  it("step_add of a step after a turn says its side", async () => {
    const host = app();
    await run(host, "step_add", { type: "turn" });
    const said = await run(host, "step_add", { type: "pocket", shapeIds: [0] });
    expect(said.step).toMatchObject({ side: 2, sideName: "Side 2" });
  });
});

describe("the files of a list with a turn", () => {
  const steps: Step[] = [
    { ...newStep("pocket", [0], [], DEFAULT_SETUP), id: "a", name: "Front" },
    { ...turnStep([]), id: "t", name: "Flip" },
    { ...newStep("pocket", [0], [], DEFAULT_SETUP), id: "b", name: "Back" },
  ];
  const sides = [
    { stepId: "a", side: 1, sideName: "side 1", face: "top", stretch: 0, lie: null, rotation: [] },
    { stepId: "t", side: 2, sideName: "side 2", face: "bottom", stretch: 1, lie: "turned over about Y: the left edge is now on the right", rotation: [], turn: "turned over about Y" },
    { stepId: "b", side: 2, sideName: "side 2", face: "bottom", stretch: 1, lie: "turned over about Y: the left edge is now on the right", rotation: [] },
  ] as never;

  it("says for a file its side, the turn before it and how the material lies", () => {
    expect(fileSide(steps, sides, ["a"])).toEqual({ side: 1, sideName: "Side 1", up: "top", lie: "as laid down" });
    expect(fileSide(steps, sides, ["b"])).toEqual({ side: 2, sideName: "Side 2", turnBefore: "turned over about Y", up: "bottom", lie: "turned over about Y: the left edge is now on the right" });
    expect(fileSide(steps, [], ["b"])).toEqual({});
  });

  it("lists the turns between the files", () => {
    expect(turnsBetween(steps, sides)).toEqual([{ id: "t", name: "Flip", turn: "turned over about Y", from: "Side 1", to: "Side 2" }]);
    expect(turnsBetween(steps, [])).toBeUndefined();
  });

  it("timeline_build names the side of each step and of each file", async () => {
    const cells = new Float32Array(4);
    const snap = { heights: cells, owners: new Uint8Array(4), unders: cells, floors: cells };
    const step = (stepId: string, byHand: boolean, file: number | null) => ({ stepId, byHand, file, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array() });
    mocks.result = {
      cell: 1, nx: 2, ny: 2, simulatedCell: 1, thickness: 4, glued: [], parts: [],
      files: [{ stepIds: ["a"], built: null, complete: true, errors: [], problems: [] }, { stepIds: ["b"], built: null, complete: true, errors: [], problems: [] }],
      snapshots: [snap, snap, snap, snap],
      steps: [step("a", false, 0), step("t", true, null), step("b", false, 1)],
    } as unknown as StockTimeline;
    const got = await run(app(steps), "timeline_build");
    expect(got.steps.map((s: { sideName: string }) => s.sideName)).toEqual(["Side 1", "Side 2", "Side 2"]);
    expect(got.steps[1]).toMatchObject({ byHand: true, turn: "turned over about Y" });
    expect(got.files[0]).toMatchObject({ side: 1 });
    expect(got.files[0].turnBefore).toBeUndefined();
    expect(got.files[1]).toMatchObject({ side: 2, sideName: "Side 2", turnBefore: "turned over about Y" });
  });

  it("gcode_export names the side of each file and the turn between them", async () => {
    const cells = new Float32Array(4);
    const snap = { heights: cells, owners: new Uint8Array(4), unders: cells, floors: cells };
    const step = (stepId: string, byHand: boolean, file: number | null) => ({ stepId, byHand, file, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: step_stats, path: new Float32Array() });
    const step_stats = { minutes: 1, toolChangeMinutes: 0 };
    const built = (fileName: string) => ({ fileName, gcode: "G0", stock: { width: 100, height: 80, thickness: 4 }, stats: { lines: 2, cuttingLength: 0, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, tools: [], perTool: [] }, before: [], warnings: [], notes: [], narrow: [] });
    mocks.result = {
      cell: 1, nx: 2, ny: 2, simulatedCell: 1, thickness: 4, glued: [], parts: [],
      files: [
        { stepIds: ["a"], built: built("project-side-1.nc"), complete: true, errors: [], problems: [] },
        { stepIds: ["b"], built: built("project-side-2.nc"), complete: true, errors: [], problems: [] },
      ],
      snapshots: [snap, snap, snap, snap],
      steps: [step("a", false, 0), { ...step("t", true, null), stats: null }, step("b", false, 1)],
    } as unknown as StockTimeline;
    const got = await run(app(steps), "gcode_export", {});
    expect(got.refused).toBeUndefined();
    expect(got.made.map((m: { fileName: string }) => m.fileName)).toEqual(["project-side-1.nc", "project-side-2.nc"]);
    expect(got.made[0]).toMatchObject({ side: 1, sideName: "Side 1" });
    expect(got.made[1]).toMatchObject({ side: 2, turnBefore: "turned over about Y" });
    expect(got.turns).toEqual([{ id: "t", name: "Flip", turn: "turned over about Y", from: "Side 1", to: "Side 2" }]);
  });

  it("timeline_build of a list with no turn says nothing of sides", async () => {
    const cells = new Float32Array(4);
    const snap = { heights: cells, owners: new Uint8Array(4), unders: cells, floors: cells };
    mocks.result = {
      cell: 1, nx: 2, ny: 2, simulatedCell: 1, thickness: 4, glued: [], parts: [],
      files: [{ stepIds: ["p1"], built: null, complete: true, errors: [], problems: [] }],
      snapshots: [snap, snap],
      steps: [{ stepId: "p1", byHand: false, file: 0, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array() }],
    } as unknown as StockTimeline;
    const got = await run(app(), "timeline_build");
    expect("side" in got.steps[0]).toBe(false);
    expect("side" in got.files[0]).toBe(false);
  });
});

describe("stock_render from below", () => {
  /** 3 × 2 cells, 4 mm thick: the underside is cut 2 mm up at the left cell of the first row. */
  const under = Float32Array.from([-2, -4, -4, -4, -4, NaN]);
  const stock = (underside: Float32Array | undefined): StockTimeline => {
    const cells = new Float32Array(6);
    const snap = { heights: cells, owners: new Uint8Array(6), unders: cells, floors: cells };
    return {
      cell: 1, nx: 3, ny: 2, simulatedCell: 1, thickness: 4, glued: [], parts: [], files: [],
      snapshots: [snap, snap, { ...snap, ...(underside ? { underside } : {}) }],
      steps: [
        { stepId: "t", byHand: true, file: null, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array() },
        { stepId: "b", byHand: false, file: 0, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array() },
      ],
    } as unknown as StockTimeline;
  };
  const turned = (): Step[] => [{ ...turnStep([]), id: "t" }, { ...newStep("pocket", [0], [], DEFAULT_SETUP), id: "b", name: "Back" }];

  it("draws the underside as the top is, cut where it stands up, left and right as seen looking up", async () => {
    mocks.result = stock(under);
    const got = await run(app(turned()), "stock_render", { from: "below" });
    expect(got.from).toBe("below");
    expect(got.sideUp).toBe(2);
    expect(got.what).toContain("underside");
    expect(got.images[0].label).toContain("From below");
    const drawn = (mocks.relief[0] as { heights: Float32Array }).heights;
    // The cut cell, the left of the first row, is the right one of it seen from below; the rest is uncut (the NaN too).
    expect(Array.from(drawn)).toEqual([0, 0, -2, 0, 0, 0]);
  });

  it("is from above unless it says, as it was", async () => {
    mocks.result = stock(under);
    const got = await run(app(turned()), "stock_render", {});
    expect(got.from).toBeUndefined();
    expect(got.images[0].label).toMatch(/^From above/);
  });

  it("says in words where there is no underside", async () => {
    mocks.result = stock(Float32Array.from([]));
    expect((await run(app(turned()), "stock_render", { from: "below" })).refused).toContain("no underside to look at");
    mocks.result = stock(undefined);
    expect((await run(app(turned()), "stock_render", { from: "below" })).refused).toContain("not available");
    expect(mocks.relief).toHaveLength(0);
  });

  it("is not for a step's own board or for the difference from the parts", async () => {
    mocks.result = stock(under);
    expect((await run(app(turned()), "stock_render", { from: "below", stepId: "b" })).refused).toContain("not for a step's own board");
    expect((await run(app(turned()), "stock_render", { from: "below", against: true })).refused).toContain("against is for the stock seen from above");
  });

  it("belowHeights turns the underside to heights of a cut, and not a number where the grid does not fit", () => {
    expect(belowHeights({ underside: under }, 3, 2, 4)).toEqual({ heights: Float32Array.from([0, 0, -2, 0, 0, 0]), open: 0 });
    expect(belowHeights({ underside: under }, 2, 2, 4)).toHaveProperty("why");
  });
});
