// An agent's commands as far as open lines and V-bit contours go, run
// against the app's own reducer: no window and no core are needed for these.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Project, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const endMill = { id: "m", name: "End mill", kind: "flat_end", diameter: 3.175, shankDiameter: 3.175, flutes: 1, cutting: [] } as unknown as Tool;
const vbit = { id: "v", name: "V-bit", kind: "v_bit", diameter: 6, tipAngle: 60, tipDiameter: 0.1, shankDiameter: 6, flutes: 2, cutting: [] } as unknown as Tool;

/** A stock 80 by 60 with one square on it, the two tools in the list, and a host that changes it as the page would. */
function app(): Host & { now(): AppState } {
  const design: Design = {
    sourceName: "",
    width: 80,
    height: 60,
    scale: 1,
    mirror: false,
    regions: [
      {
        id: 0,
        outer: [
          [10, 10],
          [30, 10],
          [30, 30],
          [10, 30],
        ],
        holes: [],
      },
    ],
  };
  let state: AppState = { ...initial, ready: true, tools: [endMill, vbit], project: { ...initial.project, design } as Project };
  return {
    state: () => state,
    now: () => state,
    preview: (action: Action) => reducer(state, action),
    apply: async (action: Action) => (state = reducer(state, action)),
  };
}

/** What a command answers, or the sentence it refuses with. */
async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

describe("an agent drawing lines", () => {
  it("adds an open line, and says of it that it is one and how long", async () => {
    const host = app();
    const added = await run(host, "shape_add", { shape: "line", points: [[40, 10], [40, 30], [60, 30]] });
    expect(added.shape).toMatchObject({ id: 1, open: true, length: 40, holes: 0 });
    const kept = host.now().project.design!.regions[1];
    expect(kept).toMatchObject({ open: true, holes: [] });
    expect(kept.outer).toHaveLength(3);
    // The square is no line, and says nothing of being one.
    const all = await run(host, "project_get", {});
    expect(all.shapes[0].open).toBeUndefined();
    expect(all.shapes[1].open).toBe(true);
  });

  it("refuses a line that is none, and an outline of two points", async () => {
    const host = app();
    expect((await run(host, "shape_add", { shape: "line", points: [[5, 5], [5, 5]] })).refused).toContain("A line needs two points or more");
    expect((await run(host, "shape_add", { shape: "outline", points: [[5, 5], [9, 5]] })).refused).toBe("An outline needs 3 points or more. Two make a line.");
    expect(host.now().project.design!.regions).toHaveLength(1);
  });
});

describe("an agent's steps on lines", () => {
  const withLine = async () => {
    const host = app();
    const line = await run(host, "shape_add", { shape: "line", points: [[40, 10], [60, 30]] });
    return { host, line: line.shape.id as number };
  };

  it("takes a line into a contour, and into no other step", async () => {
    const { host, line } = await withLine();
    for (const type of ["pocket", "drill", "chamfer", "vcarve"]) {
      const refused = await run(host, "step_add", { type, shapeIds: [line] });
      expect(refused.refused, type).toBe(`Shape ${line} is an open line, which only a contour can run along.`);
    }
    // Nor beside a shape with an area.
    expect((await run(host, "step_add", { type: "pocket", shapeIds: [0, line] })).refused).toContain("is an open line");
    expect(host.now().project.steps).toHaveLength(0);
    const contour = await run(host, "step_add", { type: "contour", shapeIds: [0, line] });
    expect(contour.step.shapeIds).toEqual([0, line]);
    // A step that is no contour does not take one later either.
    const pocket = await run(host, "step_add", { type: "pocket", shapeIds: [0] });
    expect((await run(host, "step_update", { id: pocket.step.id, shapeIds: [0, line] })).refused).toContain("is an open line");
  });

  it("gives a contour a depth and no tabs when a V-bit is named and nothing else", async () => {
    const { host, line } = await withLine();
    const engraved = await run(host, "step_add", { type: "contour", shapeIds: [line], task: { toolId: "v" } });
    expect(engraved.step.task).toMatchObject({ toolId: "v", depth: 1, tabs: false });
    // What is said stays as said, and is refused where a V-bit cannot do it.
    expect((await run(host, "step_add", { type: "contour", shapeIds: [line], task: { toolId: "v", tabs: true } })).refused).toBe("task.tabs must be false for a V-bit, which leaves none.");
    expect((await run(host, "step_add", { type: "contour", shapeIds: [line], task: { toolId: "v", depth: null } })).refused).toBe(
      "task.depth must be a number for a V-bit, which does not cut through the stock.",
    );
    // An end mill's contour stays as a contour starts: through the stock, with tabs.
    const cut = await run(host, "step_add", { type: "contour", shapeIds: [0], task: { toolId: "m" } });
    expect(cut.step.task).toMatchObject({ toolId: "m", depth: null, tabs: true });
    // Changing its tool to the V-bit gives it what the V-bit needs.
    const changed = await run(host, "step_update", { id: cut.step.id, task: { toolId: "v" } });
    expect(changed.step.task).toMatchObject({ toolId: "v", depth: 1, tabs: false });
    // No other kind of tool cuts a contour.
    expect((await run(host, "step_update", { id: cut.step.id, task: { toolId: "nope" } })).refused).toContain('There is no tool "nope"');
  });
});
