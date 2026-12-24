// An agent scaling a part, with the page's own scaling taken in place of the core.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

const { scalePartIn } = vi.hoisted(() => ({ scalePartIn: vi.fn() }));
vi.mock("../model/live", () => ({ featureNotes: { get: () => undefined }, scalePartIn }));

import type { Design, PlacedModel, Project } from "../core/types";
import { withFeatures } from "../model/features";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };

function app(model: PlacedModel = part): Host {
  const drawn: Design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [], models: [model] };
  const design = withFeatures(drawn, 1, [{ outer: [[20, 30], [100, 30], [100, 90], [20, 90]], holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } }], []);
  let state: AppState = { ...initial, ready: true, project: { ...initial.project, design } as Project };
  return { state: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
}

const run = async (host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> =>
  runCommand(name, input, host).catch((e: Error) => ({ refused: e.message })) as Promise<Record<string, any>>;

describe("model_scale", () => {
  it("scales the part about the point named, and answers what became of its shapes", async () => {
    const what = { changed: [0], inSteps: [], same: [], added: [], lost: [], gone: [] };
    scalePartIn.mockResolvedValueOnce({ how: "scaled", placed: { ...part, scale: 1.2, size: [96, 72, 14.4] }, about: [20, 90, 6], what, notes: ["a note"], unreached: 7.00049, text: "bracket.step: part now 96 × 72 × 14.4 mm." });
    const host = app();
    const got = await run(host, "model_scale", { id: 1, scale: 1.2, about: { x: "left", y: "top" } });
    expect(scalePartIn).toHaveBeenLastCalledWith(expect.anything(), 1, 1.2, [20, 90, 6]);
    expect(got).toMatchObject({ how: "scaled", model: { id: 1, width: 96, tall: 14.4, scale: 1.2 }, shapes: what, said: "bracket.step: part now 96 × 72 × 14.4 mm.", found: ["a note"], unreached: 7 });
  });

  it("scales about the middle unless told, and says where nothing was changed", async () => {
    scalePartIn.mockResolvedValueOnce({ how: "same", placed: part, about: [0, 0, 0] });
    expect(await run(app(), "model_scale", { id: 1, scale: 1 })).toMatchObject({ how: "same", said: "bracket.step is that size already: nothing changed." });
    expect(scalePartIn.mock.lastCall![3]).toEqual([60, 60, 6]);
    scalePartIn.mockResolvedValueOnce({ how: "failed", why: "No file." });
    expect((await run(app(), "model_scale", { id: 1, scale: 2 })).refused).toBe("Nothing was changed: No file.");
    scalePartIn.mockResolvedValueOnce({ how: "dropped" });
    expect((await run(app(), "model_scale", { id: 1, scale: 2 })).refused).toContain("changed or taken away");
  });

  it("is refused a part not there and a size out of the limits", async () => {
    scalePartIn.mockClear();
    expect((await run(app(), "model_scale", { id: 9, scale: 2 })).refused).toContain("There is no model 9");
    for (const scale of [0.05, 11]) expect((await run(app(), "model_scale", { id: 1, scale })).refused).toBeTruthy();
    expect(scalePartIn).not.toHaveBeenCalled();
  });
});

describe("a part's scale", () => {
  it("is told where it is not 1", async () => {
    expect((await run(app({ ...part, scale: 0.5 }), "project_get", {})).models[0].scale).toBe(0.5);
    expect("scale" in (await run(app(), "project_get", {})).models[0]).toBe(false);
  });

  it("is what shapes_scale points to for a part's shape", async () => {
    expect((await run(app(), "shapes_scale", { ids: [0], factor: 2 })).refused).toContain("model_scale makes it another size");
  });
});
