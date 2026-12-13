// An agent's commands as far as ball end mills and tapered balls go: a contour takes either, as a groove with a depth and no tabs,
// and no other step takes one. Run against the app's own reducer: no window and no core are needed for these.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Project, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const endMill = { id: "m", name: "End mill", kind: "flat_end", diameter: 3.175, shankDiameter: 3.175, flutes: 1, cutting: [] } as unknown as Tool;
const ball = { id: "b", name: "Ø3 Ball", kind: "ball_end", diameter: 3, shankDiameter: 3, flutes: 2, cutting: [] } as unknown as Tool;
const tapered = { id: "t", name: "R0.25 Tapered Ball", kind: "tapered_ball", diameter: 3.175, tipDiameter: 0.5, tipAngle: 30, fluteLength: 12, shankDiameter: 3.175, flutes: 2, cutting: [] } as unknown as Tool;

function app(): Host & { now(): AppState } {
  const design: Design = { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] };
  let state: AppState = { ...initial, ready: true, tools: [endMill, ball, tapered], project: { ...initial.project, design } as Project };
  return { state: () => state, now: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
}

async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

describe("an agent cutting a contour with a ball", () => {
  it("chooses a ball end mill or a tapered ball for a contour, which then has a depth and no tabs", async () => {
    const host = app();
    for (const id of ["b", "t"]) {
      const added = await run(host, "step_add", { type: "contour", shapeIds: [0], task: { toolId: id } });
      expect(added.refused, id).toBeUndefined();
      expect(added.step.task).toMatchObject({ toolId: id, depth: 1, tabs: false });
    }
  });

  it("changes a contour's tool to a ball, which gives it what a groove needs, and back to an end mill", async () => {
    const host = app();
    const cut = await run(host, "step_add", { type: "contour", shapeIds: [0], task: { toolId: "m" } });
    expect(cut.step.task).toMatchObject({ toolId: "m", depth: null, tabs: true });
    const changed = await run(host, "step_update", { id: cut.step.id, task: { toolId: "b" } });
    expect(changed.step.task).toMatchObject({ toolId: "b", depth: 1, tabs: false });
    // A depth said with it stays.
    const deeper = await run(host, "step_update", { id: cut.step.id, task: { toolId: "t", depth: 2.5 } });
    expect(deeper.step.task).toMatchObject({ toolId: "t", depth: 2.5, tabs: false });
  });

  it("refuses what a groove cannot do, in words that name the tool", async () => {
    const host = app();
    expect((await run(host, "step_add", { type: "contour", shapeIds: [0], task: { toolId: "b", tabs: true } })).refused).toBe("task.tabs must be false for a ball end mill, which leaves none.");
    expect((await run(host, "step_add", { type: "contour", shapeIds: [0], task: { toolId: "t", depth: null } })).refused).toBe(
      "task.depth must be a number for a tapered ball, which does not cut through the stock.",
    );
    expect(host.now().project.steps).toHaveLength(0);
  });

  it("refuses a ball in any other step, and says what the step takes", async () => {
    const host = app();
    for (const id of ["b", "t"]) {
      expect((await run(host, "step_add", { type: "pocket", shapeIds: [0], task: { clearingToolIds: [id] } })).refused, id).toContain("takes flat end mill");
      expect((await run(host, "step_add", { type: "facing", shapeIds: [0], task: { toolId: id } })).refused, id).toContain("takes flat end mill");
      expect((await run(host, "step_add", { type: "chamfer", shapeIds: [0], task: { toolId: id } })).refused, id).toContain("takes v-bit or corner-rounding bit");
      expect((await run(host, "step_add", { type: "drill", shapeIds: [0], task: { toolId: id } })).refused, id).toContain("takes drill or flat end mill");
      expect((await run(host, "step_add", { type: "vcarve", shapeIds: [0], task: { vbitToolId: id } })).refused, id).toContain("takes v-bit");
    }
    expect(host.now().project.steps).toHaveLength(0);
  });

  it("names the kinds a contour takes when it is given a tool that is none", async () => {
    const host = app();
    const drill = { id: "d", name: "Drill", kind: "drill", diameter: 3, shankDiameter: 3, tipAngle: 118, flutes: 2, cutting: [] } as unknown as Tool;
    await host.apply({ type: "setTools", tools: [endMill, ball, tapered, drill] } as unknown as Action);
    const refused = await run(host, "step_add", { type: "contour", shapeIds: [0], task: { toolId: "d" } });
    expect(refused.refused).toContain("takes flat end mill, ball end mill, tapered ball or v-bit");
  });

  it("lists the two kinds of ball as they are, and finds them by kind", async () => {
    const host = app();
    const all = await run(host, "tools_list", {});
    expect(all.tools.find((t: any) => t.id === "t")).toMatchObject({ kind: "tapered_ball", diameter: 3.175, tipDiameter: 0.5, tipAngle: 30 });
    const only = await run(host, "tools_list", { kind: "tapered_ball" });
    expect(only.tools.map((t: any) => t.id)).toEqual(["t"]);
  });
});
