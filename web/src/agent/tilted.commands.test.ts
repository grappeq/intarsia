// An agent turning a part by any angle and being told of a tilted one, run against the app's own reducer and the page's own
// turning (model/turnPart.ts), with a core that is made up: no window, reader or core is needed.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

/** What the made-up core was asked to turn a part to. */
const asked: { angles: number[]; about: number[] }[] = [];
let refuses = false;

vi.mock("../model/live", async () => {
  const { turnPart } = await import("../model/turnPart");
  return {
    featureNotes: { get: () => undefined },
    partOf: async () => {
      throw new Error("This model is not kept in this browser.");
    },
    turnPartIn: (app: Host, modelId: number, angles: [number, number, number], about: [number, number, number]) =>
      turnPart(
        {
          project: () => app.state().project,
          find: async () => [],
          change: async (update) => (await app.apply({ type: "editDrawing", update })).project,
          turned: async (model, to, point) => {
            if (refuses) throw new Error("the part would go below the stock");
            asked.push({ angles: [...to], about: [...point] });
            const [x, y, turn] = to;
            const { tilt: _tilt, turn: _turn, ...rest } = model;
            return { placed: { ...rest, ...(x || y ? { tilt: [x, y] as [number, number] } : {}), ...(turn ? { turn } : {}) }, about: point };
          },
        },
        modelId,
        angles,
        about,
      ),
  };
});

import type { Design, PlacedModel, Project } from "../core/types";
import { newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "c".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12], ...extra });

function app(model: PlacedModel): Host & { now(): AppState } {
  const design: Design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [], models: [model] };
  let state: AppState = { ...initial, ready: true, project: { ...initial.project, design } as Project };
  return { state: () => state, now: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
}

async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

const kept = (host: { now(): AppState }) => host.now().project.design!.models![0];

describe("an agent told of a tilted part", () => {
  it("is given its angles and no side up", async () => {
    const { models } = await run(app(part({ tilt: [0, 32.5], turn: 15 })), "project_get", {});
    expect(models[0].angles).toEqual({ x: 0, y: 32.5, z: 15 });
    expect("sideUp" in models[0]).toBe(false);
    expect("turn" in models[0]).toBe(false);
  });

  it("is told the simplest way of saying how it stands", async () => {
    const { models } = await run(app(part({ tilt: [180, 60], turn: 180 })), "project_get", {});
    expect(models[0].angles).toEqual({ x: 0, y: 120, z: 0 });
  });
});

describe("an agent turning a part by angles", () => {
  it("turns it about its middle, not rounded, as one step to undo, and says the angles", async () => {
    asked.length = 0;
    const host = app(part({ lift: 2 }));
    const answer = await run(host, "model_place", { id: 1, angles: { x: 12.3456789, y: 0, z: 0 } });
    expect(asked).toEqual([{ angles: [12.3456789, 0, 0], about: [60, 60, 8] }]);
    expect(kept(host).tilt).toEqual([12.3456789, 0]);
    expect(answer.angles).toEqual({ x: 12.346, y: 0, z: 0 });
    expect(answer.model.angles).toEqual(answer.angles);
    expect(host.now().undo.length).toBe(1);
  });

  it("keeps the angles left out, and turns about the point named", async () => {
    asked.length = 0;
    const host = app(part({ tilt: [10.123456, 20], turn: 90 }));
    // Turned a quarter, the box round the 80 by 60 part is 60 by 80.
    await run(host, "model_place", { id: 1, angles: { y: 30 }, about: { x: "left", y: "top", z: "bottom" } });
    expect(asked).toEqual([{ angles: [10.123456, 30, 90], about: [20, 110, 0] }]);
  });

  it("gives the angles of a turn that leaves a side squarely up", async () => {
    const host = app(part({ tilt: [10, 0] }));
    const answer = await run(host, "model_place", { id: 1, angles: { x: 0 } });
    expect(answer.angles).toEqual({ x: 0, y: 0, z: 0 });
    expect(answer.model).toMatchObject({ sideUp: "+z", turn: 0 });
  });

  it("names the shapes steps use that the turned part no longer has", async () => {
    const model = part();
    const host = app(model);
    const project = host.now().project;
    project.design!.regions = [{ id: 7, outer: [[20, 30], [30, 30], [30, 40]], holes: [], feature: { model: 1, key: "area@+z", kind: "area", floor: 6 } }];
    project.steps = [newStep("pocket", [7], [], project.setup)];
    const answer = await run(host, "model_place", { id: 1, angles: { x: 30 } });
    expect(answer.lostShapes).toEqual([7]);
  });

  it.each([
    [{ sideUp: "-z" }, "sideUp"],
    [{ turn: 90 }, "turn"],
    [{ x: 5, lift: 1 }, "x, lift"],
    [{ body: 0 }, "body"],
  ])("refuses angles given with %o, changing nothing", async (with_, named) => {
    const host = app(part());
    const before = kept(host);
    expect((await run(host, "model_place", { id: 1, angles: { x: 30 }, ...with_ })).refused).toContain(`cannot be given with ${named}`);
    expect(kept(host)).toBe(before);
  });

  it("refuses a point to turn about with no angles, and an axis that is none", async () => {
    const host = app(part());
    expect((await run(host, "model_place", { id: 1, about: { x: "left" } })).refused).toContain("give angles with it");
    expect((await run(host, "model_place", { id: 1, angles: { w: 1 } })).refused).toContain("angles.w");
  });

  it("says why where the core will not turn the part", async () => {
    refuses = true;
    const host = app(part());
    expect((await run(host, "model_place", { id: 1, angles: { x: 30 } })).refused).toContain("the part would go below the stock");
    expect(host.now().undo.length).toBe(0);
    refuses = false;
  });
});
