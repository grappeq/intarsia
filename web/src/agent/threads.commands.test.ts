// An agent's commands as far as thread milling goes: step_settings names the settings, step_add takes a thread task and
// chooses the thread mill (and still the drill of a drilling), step_update changes it, and a tool that is no thread mill
// is refused. Run against the app's own reducer: no window and no core are needed for these.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Project, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";
import { withThreadMillPicked } from "./threadMill";

const mill = (id: string, d: number, p: number) => ({ id, name: `M${d}×${p} mill`, kind: "thread_mill", diameter: d * 0.8, shankDiameter: 3.175, fluteLength: 12, threadDiameter: d, pitch: p, flutes: 3, cutting: [] }) as unknown as Tool;
const drill = { id: "d", name: "Ø3.3 Drill", kind: "drill", diameter: 3.3, shankDiameter: 3.3, tipAngle: 118, flutes: 2, cutting: [] } as unknown as Tool;
const endMill = { id: "m", name: "End mill", kind: "flat_end", diameter: 3.175, shankDiameter: 3.175, flutes: 1, cutting: [] } as unknown as Tool;

function app(tools: Tool[]): Host & { now(): AppState } {
  const design: Design = { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] };
  let state: AppState = { ...initial, ready: true, tools, project: { ...initial.project, design } as Project };
  return { state: () => state, now: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
}

async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

describe("step_settings for a thread", () => {
  it("gives the defaults and a note for each setting", async () => {
    const out = await run(app([]), "step_settings", { type: "thread" });
    const thread = out.types[0];
    expect(thread.what).toBe("Thread");
    expect(thread.defaults).toMatchObject({ type: "thread", diameter: 3, pitch: 0.5, hand: "right", depth: null, hole: null, holesThere: false, passes: null, spring: true, looser: 0 });
    for (const key of ["diameter", "pitch", "hand", "depth", "startDepth", "hole", "holesThere", "passes", "spring", "looser", "toolId"]) expect(thread.settings[key], key).toBeTruthy();
    expect(thread.settings.diameter).toContain("1 to 30");
    expect(thread.setupUsed).toContain("throughCut");
  });
});

describe("step_add of a thread", () => {
  it("chooses the thread mill sold for the thread, else the only one", async () => {
    const host = app([endMill, mill("m3", 3, 0.5), mill("m4", 4, 0.7)]);
    const added = await run(host, "step_add", { type: "thread", shapeIds: [0], task: { diameter: 4, pitch: 0.7 } });
    expect(added.refused).toBeUndefined();
    expect(added.step.task).toMatchObject({ type: "thread", diameter: 4, pitch: 0.7, toolId: "m4" });
    const alone = app([endMill, mill("m3", 3, 0.5)]);
    expect((await run(alone, "step_add", { type: "thread", shapeIds: [0], task: { diameter: 5, pitch: 0.8 } })).step.task.toolId).toBe("m3");
  });

  it("leaves the tool to be named where several mills fit none, and says so", async () => {
    const host = app([mill("m3", 3, 0.5), mill("m4", 4, 0.7)]);
    const added = await run(host, "step_add", { type: "thread", shapeIds: [0], task: { diameter: 5, pitch: 0.8 } });
    expect(added.step.task.toolId).toBeNull();
    expect(JSON.stringify(added)).toContain("thread mill");
  });

  it("keeps the tool an agent names, and still chooses the drill of a drilling", async () => {
    const host = app([drill, mill("m3", 3, 0.5), mill("m4", 4, 0.7)]);
    const named = await run(host, "step_add", { type: "thread", shapeIds: [0], task: { diameter: 4, pitch: 0.7, toolId: "m3" } });
    expect(named.step.task.toolId).toBe("m3");
    const drilling = await run(host, "step_add", { type: "drill", shapeIds: [0] });
    expect(drilling.step.task.toolId).toBe("d");
  });

  it("refuses a tool that is no thread mill, in words that name what it takes", async () => {
    const host = app([drill, endMill, mill("m3", 3, 0.5)]);
    expect((await run(host, "step_add", { type: "thread", shapeIds: [0], task: { toolId: "d" } })).refused).toContain("takes thread mill");
    expect((await run(host, "step_add", { type: "thread", shapeIds: [0], task: { toolId: "m" } })).refused).toContain("takes thread mill");
    expect(host.now().project.steps).toHaveLength(0);
  });

  it("refuses numbers outside the limits", async () => {
    const host = app([mill("m3", 3, 0.5)]);
    expect((await run(host, "step_add", { type: "thread", shapeIds: [0], task: { diameter: 40 } })).refused).toBe("task.diameter must be a number from 1 to 30.");
    expect((await run(host, "step_add", { type: "thread", shapeIds: [0], task: { diameter: 3, pitch: 1.6 } })).refused).toContain("half the diameter");
    expect((await run(host, "step_add", { type: "thread", shapeIds: [0], task: { hand: "up" } })).refused).toContain("hand");
  });
});

describe("step_update of a thread", () => {
  it("changes its settings and takes a hole and passes away again with null", async () => {
    const host = app([mill("m3", 3, 0.5)]);
    const added = await run(host, "step_add", { type: "thread", shapeIds: [0], task: { hole: 2.4, passes: 3, hand: "left", depth: 5 } });
    expect(added.step.task).toMatchObject({ hole: 2.4, passes: 3, hand: "left", depth: 5 });
    const changed = await run(host, "step_update", { id: added.step.id, task: { hole: null, passes: null, depth: null, holesThere: true, looser: 0.1 } });
    expect(changed.refused).toBeUndefined();
    expect(changed.step.task).toMatchObject({ hole: null, passes: null, depth: null, holesThere: true, looser: 0.1 });
  });

  it("shows a thread step with no tool as lacking one", async () => {
    const host = app([]);
    const added = await run(host, "step_add", { type: "thread", shapeIds: [0] });
    expect(added.step.task.toolId).toBeNull();
    expect(JSON.stringify(added.missing ?? added.step)).toMatch(/thread mill/i);
  });
});

describe("an agent's thread step and its tools", () => {
  const thread = async (host: ReturnType<typeof app>, task: Record<string, unknown> = {}) => (await run(host, "step_add", { type: "thread", shapeIds: [0], task: { diameter: 3, pitch: 0.5, hole: 2.4, ...task } })).step;
  const update = (host: ReturnType<typeof app>, id: string, task: Record<string, unknown>) => run(host, "step_update", { id, task });
  const tools = () => [mill("m3", 3, 0.5), mill("m4", 4, 0.7)];

  it("changes the mill to the one sold when the diameter and pitch change, and keeps the typed hole", async () => {
    const host = app(tools());
    const step = await thread(host);
    expect(step.task.toolId).toBe("m3");
    const changed = await update(host, step.id, { diameter: 4, pitch: 0.7 });
    expect(changed.step.task).toMatchObject({ diameter: 4, pitch: 0.7, toolId: "m4", hole: 2.4 });
    expect(changed.mill).toBe('Mill changed to "M4×0.7 mill", sold for M4×0.7.');
  });

  it("changes the mill when the pitch alone changes", async () => {
    const host = app([mill("a", 3, 0.5), mill("b", 3, 0.35)]);
    const step = await thread(host);
    expect(step.task.toolId).toBe("a");
    const changed = await update(host, step.id, { pitch: 0.35 });
    expect(changed.step.task.toolId).toBe("b");
    expect(changed.mill).toBe('Mill changed to "M3×0.35 mill", sold for M3×0.35.');
  });

  it("keeps a mill whose pitch suits the new thread", async () => {
    const host = app([mill("m3", 3, 0.5), mill("m4", 4, 0.7)]);
    const step = await thread(host);
    const changed = await update(host, step.id, { diameter: 3.5 });
    expect(changed.step.task.toolId).toBe("m3");
    expect(changed.mill).toBe('Mill kept: "M3×0.5 mill" has the thread\'s pitch.');
  });

  it("keeps the mill and says so where none is sold for the new thread among several", async () => {
    const host = app(tools());
    const step = await thread(host);
    const changed = await update(host, step.id, { diameter: 5, pitch: 0.8 });
    expect(changed.step.task).toMatchObject({ toolId: "m3", hole: 2.4 });
    // A mill of another pitch is not said to suit.
    expect(changed.mill).toBe('Mill kept: "M3×0.5 mill", as none in the list is sold for M5×0.8. Name another as task.toolId if it does not suit.');
    // A mill named for one thread and kept for the thread it is sold for is said so.
    const named = await thread(host, { toolId: "m4" });
    expect((await update(host, named.id, { diameter: 4, pitch: 0.7 })).mill).toBe('Mill kept: "M4×0.7 mill" is sold for M4×0.7.');
  });

  it("gives a step with no mill the one sold, or says none fits", async () => {
    const host = app([]);
    const step = await thread(host);
    expect(step.task.toolId).toBeNull();
    const none = await update(host, step.id, { diameter: 4, pitch: 0.7 });
    expect(none.step.task.toolId).toBeNull();
    expect(none.mill).toBe("No mill chosen: none in the list is sold for M4×0.7. Name one as task.toolId.");
    const withTools = app(tools());
    const bare = await thread(withTools, { toolId: null });
    expect(bare.task.toolId).toBeNull();
    const got = await update(withTools, bare.id, { diameter: 4, pitch: 0.7 });
    expect(got.step.task.toolId).toBe("m4");
  });

  it("says the only mill in the list is the only one, not sold for the thread", async () => {
    const host = app([mill("m3", 3, 0.5)]);
    const bare = await thread(host, { toolId: null });
    const got = await update(host, bare.id, { diameter: 6, pitch: 1 });
    expect(got.step.task.toolId).toBe("m3");
    expect(got.mill).toBe('Mill changed to "M3×0.5 mill", the only thread mill in the list: none in the list is sold for M6×1.');
  });

  it("does not call a mill no longer in the list kept, and changes it where one is sold", async () => {
    const host = app(tools());
    const step = await thread(host);
    const was = host.now().project.steps.find((s) => s.id === step.id)!;
    const to = (diameter: number, pitch: number) => ({ ...was, task: { ...was.task, diameter, pitch } }) as typeof was;
    // The list as it is once the step's mill has been taken out of it.
    const left = [mill("m4", 4, 0.7), mill("m5", 5, 0.8)];
    const none = withThreadMillPicked(was, to(3.5, 0.5), { diameter: 3.5 }, left);
    expect(none.mill).toBe("No mill chosen: none in the list is sold for M3.5×0.5. Name one as task.toolId.");
    const sold = withThreadMillPicked(was, to(4, 0.7), { diameter: 4, pitch: 0.7 }, left);
    expect(sold.step.task).toMatchObject({ toolId: "m4" });
    expect(sold.mill).toBe('Mill changed to "M4×0.7 mill", sold for M4×0.7.');
  });

  it("lets a tool named in the same call stand, null too", async () => {
    const host = app(tools());
    const step = await thread(host);
    const named = await update(host, step.id, { diameter: 4, pitch: 0.7, toolId: "m3" });
    expect(named.step.task.toolId).toBe("m3");
    expect(named.mill).toBeUndefined();
    const nulled = await update(host, step.id, { diameter: 3, pitch: 0.5, toolId: null });
    expect(nulled.step.task.toolId).toBeNull();
    expect(nulled.mill).toBeUndefined();
  });

  it("changes nothing and says nothing when the same values are given again", async () => {
    const host = app(tools());
    const step = await thread(host, { toolId: "m4" });
    const again = await update(host, step.id, { diameter: 3, pitch: 0.5 });
    expect(again.step.task.toolId).toBe("m4");
    expect(again).not.toHaveProperty("mill");
    expect(await update(host, step.id, { hand: "left" })).not.toHaveProperty("mill");
  });

  it("leaves a step that is no thread alone", async () => {
    const host = app(tools());
    const added = await run(host, "step_add", { type: "drill", shapeIds: [0] });
    const out = await update(host, added.step.id, { depth: 4 });
    expect(out.refused).toBeUndefined();
    expect(out).not.toHaveProperty("mill");
  });

  it("never chooses a mill with more rows of teeth", async () => {
    const rows = { ...mill("r4", 4, 0.7), teethRows: 3 } as Tool;
    const host = app([mill("m3", 3, 0.5), rows]);
    const step = await thread(host);
    const changed = await update(host, step.id, { diameter: 4, pitch: 0.7 });
    expect(changed.step.task.toolId).toBe("m3");
    expect(changed.mill).toContain('Mill kept: "M3×0.5 mill", as none in the list is sold for M4×0.7.');
  });

  it("refuses a flag that is no true or false", async () => {
    const host = app([mill("m3", 3, 0.5)]);
    expect((await run(host, "step_add", { type: "thread", shapeIds: [0], task: { spring: "yes" } })).refused).toBe("task.spring must be true or false.");
    expect((await run(host, "step_add", { type: "thread", shapeIds: [0], task: { holesThere: 1 } })).refused).toBe("task.holesThere must be true or false.");
  });

  it("does not choose a mill with more rows of teeth, and refuses one named", async () => {
    const rows = { ...mill("r", 3, 0.5), teethRows: 3 } as Tool;
    const host = app([rows]);
    expect((await run(host, "step_add", { type: "thread", shapeIds: [0] })).step.task.toolId).toBeNull();
    const named = await run(host, "step_add", { type: "thread", shapeIds: [0], task: { toolId: "r" } });
    expect(named.refused).toContain("3 rows of teeth");
    expect(named.refused).toMatch(/^task\.toolId: /);
  });

  it("lists a thread mill's reach and thread, and its teeth only for thread mills", async () => {
    const full = { ...mill("m3", 3, 0.5), shoulderLength: 8, teethRows: 1, tipFlat: 0.05, neckDiameter: 2 } as Tool;
    const host = app([full, endMill]);
    const list = (await run(host, "tools_list", {})).tools as Record<string, unknown>[];
    const one = list.find((t) => t.id === "m3")!;
    expect(one).toMatchObject({ shoulderLength: 8, threadDiameter: 3, pitch: 0.5, teethRows: 1, tipFlat: 0.05, neckDiameter: 2 });
    const plain = list.find((t) => t.id === "m")!;
    for (const key of ["teethRows", "tipFlat", "neckDiameter", "shoulderLength", "threadDiameter", "pitch"]) expect(plain, key).not.toHaveProperty(key);
  });
});
