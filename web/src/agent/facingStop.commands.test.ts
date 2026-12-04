// Where a facing's tool stops, as an agent sets it: step_add and step_update
// take stop and stopPast in task, held to what the core keeps (project.rs,
// Task::validate), step_settings names them, and project_get shows them.
import { describe, expect, it, vi } from "vitest";
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
import type { Design, FacingOp, Project, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const endMill = { id: "m", name: "End mill", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 1, cutting: [] } as unknown as Tool;
function app() {
  const design: Design = { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] };
  let state: AppState = { ...initial, ready: true, tools: [endMill], project: { ...initial.project, design } as Project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
async function refused(host: Host, name: string, input: Record<string, unknown>): Promise<string | null> {
  try {
    await runCommand(name, input, host);
    return null;
  } catch (e) {
    return (e as Error).message;
  }
}
const facing = (host: { now(): AppState }) => host.now().project.steps[0].task as FacingOp;

describe("where a facing's tool stops, set by an agent", () => {
  it("is on the edge, and not said, unless set", async () => {
    const host = app();
    await runCommand("step_add", { type: "facing", shapeIds: [0] }, host);
    expect(facing(host).stop).toBeUndefined();
    expect(facing(host).stopPast).toBeUndefined();
  });

  it("goes past the edge by 1 mm when no distance is given, and by what is given", async () => {
    const host = app();
    await runCommand("step_add", { type: "facing", shapeIds: [0], task: { stop: "past" } }, host);
    expect(facing(host)).toMatchObject({ stop: "past", stopPast: 1 });
    const id = host.now().project.steps[0].id;
    await runCommand("step_update", { id, task: { stopPast: 2.5 } }, host);
    expect(facing(host)).toMatchObject({ stop: "past", stopPast: 2.5 });
    // Inside, and back on the edge, which is said by leaving it out.
    await runCommand("step_update", { id, task: { stop: "inside", stopPast: null } }, host);
    expect(facing(host).stop).toBe("inside");
    expect(facing(host).stopPast).toBeUndefined();
    await runCommand("step_update", { id, task: { stop: "edge" } }, host);
    expect("stop" in facing(host)).toBe(false);
    await runCommand("step_update", { id, task: { stop: "inside" } }, host);
    await runCommand("step_update", { id, task: { stop: null } }, host);
    expect("stop" in facing(host)).toBe(false);
  });

  it("refuses what the core would, and leaves the step as it was", async () => {
    const host = app();
    await runCommand("step_add", { type: "facing", shapeIds: [0] }, host);
    const before = host.now().project.steps[0];
    const cases: [Record<string, unknown>, RegExp][] = [
      [{ stop: "outside" }, /task\.stop must be "inside", "edge" or "past"/],
      [{ stop: "past", stopPast: 0 }, /task\.stopPast must be a number above 0 and at most 50/],
      [{ stop: "past", stopPast: 51 }, /task\.stopPast must be a number above 0 and at most 50/],
      [{ stop: "past", stopPast: "far" }, /task\.stopPast must be a number/],
      [{ stopPast: -1 }, /task\.stopPast goes with stop "past" only/],
      [{ stopPast: 2 }, /task\.stopPast goes with stop "past" only/],
      [{ stop: "inside", stopPast: 3 }, /task\.stopPast goes with stop "past" only/],
    ];
    for (const [task, said] of cases) {
      expect(await refused(host, "step_update", { id: before.id, task }), JSON.stringify(task)).toMatch(said);
      expect(host.now().project.steps[0]).toEqual(before);
    }
    expect(await refused(host, "step_add", { type: "facing", shapeIds: [0], task: { stop: "past", stopPast: 0 } })).toMatch(/stopPast/);
    expect(host.now().project.steps.length).toBe(1);
    // Not a pocket's.
    await runCommand("step_add", { type: "pocket", shapeIds: [0] }, host);
    const pocket = host.now().project.steps[1].id;
    expect(await refused(host, "step_update", { id: pocket, task: { stop: "inside" } })).toMatch(/task\.stop is not a setting of a pocket/);
  });

  it("goes past by 1 mm when told past after a distance of 0 was kept, as an older build kept it", async () => {
    const host = app();
    await runCommand("step_add", { type: "facing", shapeIds: [0] }, host);
    const step = host.now().project.steps[0];
    // Stored by an earlier build of the agent: on the edge with a distance of 0.
    const held: AppState = { ...host.now(), project: { ...host.now().project, steps: [{ ...step, task: { ...step.task, stopPast: 0 } as FacingOp }] } };
    let state = held;
    const h: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
    expect(await refused(h, "step_update", { id: step.id, task: { stop: "past" } })).toBeNull();
    expect(facing(h)).toMatchObject({ stop: "past", stopPast: 1 });
  });

  it("writes the task the page writes: a stop that is not past keeps no distance", async () => {
    const host = app();
    await runCommand("step_add", { type: "facing", shapeIds: [0], task: { stop: "past", stopPast: 3 } }, host);
    const id = host.now().project.steps[0].id;
    await runCommand("step_update", { id, task: { stop: "inside" } }, host);
    expect(facing(host).stop).toBe("inside");
    expect("stopPast" in facing(host)).toBe(false);
    await runCommand("step_update", { id, task: { stop: "past" } }, host);
    expect(facing(host)).toMatchObject({ stop: "past", stopPast: 1 });
    await runCommand("step_update", { id, task: { stop: null } }, host);
    expect("stop" in facing(host) || "stopPast" in facing(host)).toBe(false);
  });

  it("is named by step_settings and shown by project_get", async () => {
    const host = app();
    const settings = (await runCommand("step_settings", { type: "facing" }, host)) as { types: { optional: string[]; settings: Record<string, string> }[] };
    const [the] = settings.types;
    expect(the.optional).toEqual(expect.arrayContaining(["stop", "stopPast"]));
    expect(the.settings.stop).toMatch(/"inside".*"edge" \(default\).*"past"/);
    expect(the.settings.stopPast).toMatch(/mm, more than 0 and at most 50/);
    await runCommand("step_add", { type: "facing", shapeIds: [0], task: { stop: "past", stopPast: 3 } }, host);
    const got = JSON.stringify(await runCommand("project_get", {}, host));
    expect(got).toContain('"stop":"past"');
    expect(got).toContain('"stopPast":3');
  });
});
