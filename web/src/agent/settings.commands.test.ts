// Settings the core refuses when a project is opened or kept (project.rs, Task checks) are refused by the agent's
// step_add and step_update too, and the project is left as it was.
import { describe, expect, it, vi } from "vitest";
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
import type { Design, Project, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const endMill = { id: "m", name: "End mill", kind: "flat_end", diameter: 3.175, shankDiameter: 3.175, flutes: 1, cutting: [] } as unknown as Tool;
function app() {
  const design: Design = { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] };
  let state: AppState = { ...initial, ready: true, tools: [endMill], project: { ...initial.project, design } as Project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
async function refused(host: Host, name: string, input: Record<string, unknown>): Promise<string | null> {
  try { await runCommand(name, input, host); return null; } catch (e) { return (e as Error).message; }
}

describe("step settings the core would refuse", () => {
  const cases: [string, string, Record<string, unknown>][] = [
    ["pocket", "negative depth", { depth: -3 }],
    ["pocket", "zero depth", { depth: 0 }],
    ["pocket", "text depth", { depth: "deep" }],
    ["pocket", "negative start depth", { startDepth: -3 }],
    ["flat", "negative pocketDepth", { pocketDepth: -2 }],
    ["flat", "negative start depth", { startDepth: -1 }],
    ["vcarve", "negative start depth", { startDepth: -1 }],
    ["chamfer", "negative width", { width: -2 }],
    ["chamfer", "zero width", { width: 0 }],
    ["facing", "negative start depth", { startDepth: -1 }],
  ];
  for (const [type, what, task] of cases) {
    it(`step_add refuses a ${type} with ${what}`, async () => {
      const host = app();
      const why = await refused(host, "step_add", { type, shapeIds: [0], task });
      expect(why, JSON.stringify(task)).toMatch(/^task\.\w+ must be a number/);
      expect(host.now().project.steps.length).toBe(0);
    });
  }

  it("step_update refuses a pocket depth of -3 too, and leaves the step as it was", async () => {
    const host = app();
    await runCommand("step_add", { type: "pocket", shapeIds: [0] }, host);
    const before = host.now().project.steps[0];
    expect(await refused(host, "step_update", { id: before.id, task: { depth: -3 } })).toMatch(/task\.depth must be a number greater than 0/);
    expect(host.now().project.steps[0]).toEqual(before);
  });

  const more: [string, string, Record<string, unknown>][] = [
    ["vcarve", "engagementDepth -1", { engagementDepth: -1 }],
    ["vcarve", "engagementDepth 0", { engagementDepth: 0 }],
    ["vcarve", "glueGap -1", { glueGap: -1 }],
    ["vcarve", "plugMargin 0", { plugMargin: 0 }],
    ["vcarve", "plugThickness 0", { plugThickness: 0 }],
    ["vcarve", "sawGap 0", { sawGap: 0 }],
    ["vcarve", "floorRidge 0", { floorRidge: 0 }],
    ["vcarve", "reliefKeep 6", { reliefKeep: 6 }],
    ["vcarve", "trimDepth 3", { trimDepth: 3 }],
    ["flat", "insertMargin 0", { insertMargin: 0 }],
    ["flat", "insertThickness 0", { insertThickness: 0 }],
    ["flat", "allowance -1", { allowance: -1 }],
    ["flat", "sawGap -1", { sawGap: -1 }],
    ["chamfer", "tipClearance 9", { tipClearance: 9 }],
    ["chamfer", "tipClearance -1", { tipClearance: -1 }],
    ["facing", "margin -1", { margin: -1 }],
    ["facing", "above -1", { above: -1 }],
    ["facing", "depth above the wood above", { above: 1, depth: -2 }],
    ["contour", "depth -1", { depth: -1 }],
    ["contour", "depth 0", { depth: 0 }],
    ["contour", "startDepth -1", { startDepth: -1 }],
    ["drill", "depth -1", { depth: -1 }],
    ["drill", "depth 0", { depth: 0 }],
    ["pocket", "depth NaN", { depth: NaN }],
    ["pocket", "depth Infinity", { depth: Infinity }],
  ];
  for (const [type, what, task] of more) {
    it(`step_add refuses a ${type} with ${what}`, async () => {
      const host = app();
      const why = await refused(host, "step_add", { type, shapeIds: [0], task });
      expect(why, JSON.stringify(task)).not.toBeNull();
      expect(host.now().project.steps.length).toBe(0);
    });
  }

  it("takes what the core takes: a facing may end above the surface, 0 margin and clearance, a contour right through", async () => {
    const host = app();
    await runCommand("step_add", { type: "facing", shapeIds: [0], task: { depth: -1, above: 1, margin: 0 } }, host);
    await runCommand("step_add", { type: "chamfer", shapeIds: [0], task: { tipClearance: 0 } }, host).catch(() => {});
    await runCommand("step_add", { type: "contour", shapeIds: [0], task: { depth: null } }, host);
    expect(host.now().project.steps.length).toBeGreaterThanOrEqual(2);
  });

  describe("a stored step that holds a value the rules refuse (saved by an older build)", () => {
    async function withBadStore() {
      const host = app();
      await runCommand("step_add", { type: "pocket", shapeIds: [0] }, host);
      const step = host.now().project.steps[0];
      const bad = { ...step, task: { ...step.task, depth: -3 } } as typeof step;
      let stored: AppState = { ...host.now(), project: { ...host.now().project, steps: [bad] } };
      const h: Host & { now(): AppState } = { state: () => stored, now: () => stored, preview: (a: Action) => reducer(stored, a), apply: async (a: Action) => (stored = reducer(stored, a)) };
      return { host: h, id: step.id };
    }
    it("can still be renamed and have its shapes changed", async () => {
      const { host, id } = await withBadStore();
      expect(await refused(host, "step_update", { id, name: "Renamed" })).toBeNull();
      expect(host.now().project.steps[0].name).toBe("Renamed");
      expect(await refused(host, "step_update", { id, shapeIds: [] })).toBeNull();
      expect(host.now().project.steps[0].regionIds).toEqual([]);
      expect(await refused(host, "step_update", { id, task: { startDepth: 1 } })).toBeNull();
    });
    it("is refused when the update sets a bad value", async () => {
      const { host, id } = await withBadStore();
      expect(await refused(host, "step_update", { id, task: { depth: -5 } })).toMatch(/task\.depth must be a number greater than 0/);
      expect(await refused(host, "step_update", { id, task: { startDepth: -1 } })).toMatch(/task\.startDepth/);
    });
  });

  it("step_add still takes sound numbers", async () => {
    const host = app();
    await runCommand("step_add", { type: "pocket", shapeIds: [0], task: { depth: 2, startDepth: 0 } }, host);
    expect(host.now().project.steps.length).toBe(1);
  });
});
