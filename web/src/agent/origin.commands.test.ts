// An agent setting and reading the work origin, against the app's own reducer.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Project } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

function app(): Host & { now(): AppState } {
  const design: Design = { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [] };
  let state: AppState = { ...initial, ready: true, project: { ...initial.project, design } as Project };
  return {
    state: () => state,
    now: () => state,
    preview: (action: Action) => reducer(state, action),
    apply: async (action: Action) => (state = reducer(state, action)),
  };
}

async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

describe("an agent setting the work origin", () => {
  it("reports the usual origin, and changes only what it names", async () => {
    const host = app();
    expect((await run(host, "project_get", {})).stock.origin).toEqual({ x: "left", y: "bottom", z: "top" });
    const set = await run(host, "stock_set", { origin: { x: "right", z: "bed" } });
    expect(set.stock.origin).toEqual({ x: "right", y: "bottom", z: "bed" });
    expect(host.now().project.base.origin).toEqual({ x: "right", z: "bed" });
    const again = await run(host, "stock_set", { origin: { y: "top" } });
    expect(again.stock.origin).toEqual({ x: "right", y: "top", z: "bed" });
  });

  it("keeps nothing in the project when everything is back to the default", async () => {
    const host = app();
    await run(host, "stock_set", { origin: { x: "middle" } });
    await run(host, "stock_set", { origin: { x: "left" } });
    expect(host.now().project.base.origin).toBeUndefined();
  });

  it("refuses a point or a face it does not know, and an empty origin", async () => {
    const host = app();
    expect((await run(host, "stock_set", { origin: { x: "centre" } })).refused).toMatch(/x/);
    expect((await run(host, "stock_set", { origin: { z: "floor" } })).refused).toMatch(/z/);
    expect((await run(host, "stock_set", { origin: { w: "left" } })).refused).toBeDefined();
    expect((await run(host, "stock_set", { origin: {} })).refused).toMatch(/none/);
    expect(host.now().project.base.origin).toBeUndefined();
  });
});
