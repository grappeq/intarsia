// A pocket that clears only what is left ("Only what is left"), as an agent sets it: task.rest in step_add and
// step_update (true sets it, false or null takes it away, and a pocket's alone), step_settings names it with the page's
// label, project_get shows it, and timeline_build passes on the core's feedMinutes, airMinutes and restWithout.
import { describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ result: null as unknown }));
vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string) => (method === "stockTimeline" ? Promise.resolve(mocks.result) : Promise.reject(new Error("no core in a test"))),
    cancel: () => undefined,
    call: () => Promise.reject(new Error("no core in a test")),
  },
}));
import { FIELD } from "../components/fieldLabels";
import type { Design, PocketOp, Project, StockTimeline, Tool } from "../core/types";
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
const task = (host: { now(): AppState }, at = 0) => host.now().project.steps[at].task as PocketOp;

describe("a pocket that clears only what is left, set by an agent", () => {
  it("is off, and not said, unless set", async () => {
    const host = app();
    await runCommand("step_add", { type: "pocket", shapeIds: [0] }, host);
    expect("rest" in task(host)).toBe(false);
  });

  it("is named by step_settings for a pocket alone, with the page's label", async () => {
    const said = (await runCommand("step_settings", {}, app())) as { types: { type: string; optional: string[]; settings: Record<string, string> }[] };
    const pocket = said.types.find((t) => t.type === "pocket")!;
    expect(pocket.optional).toContain("rest");
    expect(pocket.settings.rest).toMatch(/On the page: Only what is left\.$/);
    expect(FIELD.rest.label).toBe("Only what is left");
    expect(pocket.settings.rest).not.toMatch(/not yet|refused/i);
    for (const t of said.types.filter((t) => t.type !== "pocket")) {
      expect(t.optional, t.type).not.toContain("rest");
      expect(t.settings.rest, t.type).toBeUndefined();
    }
  });

  it("is set by step_add, and by step_update, and taken away by false and by null", async () => {
    const host = app();
    await runCommand("step_add", { type: "pocket", shapeIds: [0], task: { rest: true } }, host);
    expect(task(host).rest).toBe(true);
    const id = host.now().project.steps[0].id;
    await runCommand("step_update", { id, task: { rest: false } }, host);
    expect("rest" in task(host)).toBe(false);
    await runCommand("step_update", { id, task: { rest: true } }, host);
    expect(task(host).rest).toBe(true);
    await runCommand("step_update", { id, task: { rest: null } }, host);
    expect("rest" in task(host)).toBe(false);
    // Other settings keep what they were.
    await runCommand("step_update", { id, task: { rest: true } }, host);
    await runCommand("step_update", { id, task: { depth: 4 } }, host);
    expect(task(host)).toMatchObject({ rest: true, depth: 4 });
  });

  it("is not added as false", async () => {
    const host = app();
    await runCommand("step_add", { type: "pocket", shapeIds: [0], task: { rest: false } }, host);
    expect("rest" in task(host)).toBe(false);
  });

  it("is refused for any other type of step, and for what is not a boolean", async () => {
    const host = app();
    for (const type of ["contour", "facing", "chamfer", "drill", "vcarve", "flat"]) {
      const before = host.now().project.steps.length;
      expect(await refused(host, "step_add", { type, shapeIds: [0], task: { rest: true } }), type).toMatch(/task\.rest is for a pocket/);
      expect(host.now().project.steps.length).toBe(before);
    }
    await runCommand("step_add", { type: "contour", shapeIds: [0] }, host);
    const contour = host.now().project.steps[0];
    expect(await refused(host, "step_update", { id: contour.id, task: { rest: true } })).toMatch(/task\.rest is for a pocket: a contour/);
    expect(await refused(host, "step_update", { id: contour.id, task: { rest: false } })).toMatch(/task\.rest is for a pocket/);
    expect(host.now().project.steps[0]).toEqual(contour);
    await runCommand("step_add", { type: "pocket", shapeIds: [0] }, host);
    const pocket = host.now().project.steps[1];
    expect(await refused(host, "step_update", { id: pocket.id, task: { rest: "yes" } })).toMatch(/task\.rest must be true or false/);
    expect(host.now().project.steps[1]).toEqual(pocket);
  });

  it("is shown by project_get when set, and not when off", async () => {
    const host = app();
    await runCommand("step_add", { type: "pocket", shapeIds: [0], task: { rest: true } }, host);
    await runCommand("step_add", { type: "pocket", shapeIds: [0] }, host);
    const got = (await runCommand("project_get", {}, host)) as { steps: { task: Record<string, unknown> }[] };
    expect(got.steps[0].task.rest).toBe(true);
    expect("rest" in got.steps[1].task).toBe(false);
  });

  it("keeps a project that has no rest without the key", async () => {
    const host = app();
    await runCommand("step_add", { type: "pocket", shapeIds: [0] }, host);
    const round = JSON.parse(JSON.stringify(host.now().project));
    expect("rest" in round.steps[0].task).toBe(false);
    expect(JSON.stringify(round)).not.toContain('"rest"');
  });
});

describe("timeline_build passes on what the core says of the minutes and the steps without", () => {
  const step = (id: string, more: Record<string, unknown> = {}) => ({ stepId: id, byHand: false, file: null, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array(), ...more });
  const stock = (steps: unknown[]) => {
    const cells = new Float32Array(4);
    const snap = { heights: cells, owners: new Uint8Array(4), unders: cells, floors: cells };
    return { cell: 1, nx: 2, ny: 2, simulatedCell: 1, thickness: 18, glued: [], parts: [], files: [], smallest: 0.05, steps, snapshots: [snap, snap] } as unknown as StockTimeline;
  };

  it("gives feedMinutes and airMinutes rounded, restWithout when there is some, and nothing from an older core", async () => {
    const host = app();
    await runCommand("step_add", { type: "pocket", shapeIds: [0], task: { rest: true } }, host);
    const id = host.now().project.steps[0].id;
    mocks.result = stock([step(id, { feedMinutes: 12.34567, airMinutes: 6.1, restWithout: ["gone"], warnings: ["It cuts air."] })]);
    const said = (await runCommand("timeline_build", {}, host)) as { steps: Record<string, unknown>[] };
    expect(said.steps[0]).toMatchObject({ feedMinutes: 12.346, airMinutes: 6.1, restWithout: ["gone"], warnings: ["It cuts air."] });

    mocks.result = stock([step(id, { feedMinutes: 0, airMinutes: 0, restWithout: [] })]);
    const none = (await runCommand("timeline_build", {}, host)) as { steps: Record<string, unknown>[] };
    expect(none.steps[0]).toMatchObject({ feedMinutes: 0, airMinutes: 0 });
    expect("restWithout" in none.steps[0]).toBe(false);

    mocks.result = stock([step(id)]);
    const old = (await runCommand("timeline_build", {}, host)) as { steps: Record<string, unknown>[] };
    for (const key of ["feedMinutes", "airMinutes", "restWithout"]) expect(key in old.steps[0], key).toBe(false);
  });
});
