// An agent adding and resizing a cuboid or a cylinder, with the page's own adding and resizing taken in place of the core.

import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

const { loadMade, resizeMade } = vi.hoisted(() => ({ loadMade: vi.fn(), resizeMade: vi.fn() }));
vi.mock("../model/live", () => ({ featureNotes: { get: () => undefined }, bringingTo: () => "bringing", replacingTo: () => "replacing" }));
vi.mock("../state/loadMade", () => ({ loadMade }));
vi.mock("../model/resizeMade", () => ({ resizeMade }));

import type { Design, PlacedModel, Project } from "../core/types";
import { writing, writingKey } from "../model/writing";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "Cuboid 1", up: "+z", at: [20, 30], size: [80, 60, 12] };

function app(): Host {
  const design: Design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [], models: [part] };
  let state: AppState = { ...initial, ready: true, project: { ...initial.project, design } as Project };
  return { state: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
}

const run = async (name: string, input: Record<string, unknown>): Promise<Record<string, any>> => runCommand(name, input, app()).catch((e: Error) => ({ refused: e.message })) as Promise<Record<string, any>>;

beforeEach(() => {
  loadMade.mockReset();
  resizeMade.mockReset();
});

describe("model_make", () => {
  it("adds through the page's own adding, and answers as model_import does", async () => {
    loadMade.mockResolvedValue({ how: "placed", placed: part, text: "Cuboid 1: 80 × 60 × 12 mm." });
    expect(await run("model_make", { kind: "cuboid", width: 80.0004, height: 60, tall: 12, x: 20 })).toMatchObject({ how: "placed", model: { id: 1, name: "Cuboid 1", x: 20, width: 80 }, said: "Cuboid 1: 80 × 60 × 12 mm." });
    expect(loadMade).toHaveBeenLastCalledWith({ kind: "cuboid", width: 80, height: 60, tall: 12 }, "bringing", "agent", { x: 20, y: undefined });
    await run("model_make", { kind: "cylinder", diameter: 20, tall: 30 });
    expect(loadMade).toHaveBeenLastCalledWith({ kind: "cylinder", diameter: 20, tall: 30 }, "bringing", "agent", { x: undefined, y: undefined });
  });

  it("is refused a size missing, one its kind has not, and one out of the limits", async () => {
    expect((await run("model_make", { kind: "cuboid", width: 8, tall: 2 })).refused).toBe("Height is not given.");
    expect((await run("model_make", { kind: "cylinder", diameter: 8, tall: 2, width: 3 })).refused).toContain("A cylinder has no width");
    expect((await run("model_make", { kind: "cylinder", diameter: 0.05, tall: 2 })).refused).toBeTruthy();
    expect((await run("model_make", { kind: "cylinder", diameter: 8, tall: 6000 })).refused).toBeTruthy();
    expect((await run("model_make", { kind: "ball", tall: 2 })).refused).toBeTruthy();
    expect(loadMade).not.toHaveBeenCalled();
  });
});

describe("model_resize", () => {
  const what = { changed: [0], inSteps: [], same: [], added: [], lost: [], gone: [] };

  it("resizes about the middle unless told, with the sizes named alone", async () => {
    resizeMade.mockResolvedValue({ how: "replaced", placed: { ...part, size: [40, 60, 12] }, what, notes: [], text: "Cuboid 1: part now 40 × 60 × 12 mm." });
    expect(await run("model_resize", { id: 1, width: 40 })).toMatchObject({ how: "replaced", model: { width: 40 }, shapes: what, said: "Cuboid 1: part now 40 × 60 × 12 mm." });
    expect(resizeMade).toHaveBeenLastCalledWith("replacing", 1, { width: 40 }, [0.5, 0.5, 0.5]);
    await run("model_resize", { id: 1, tall: 5, about: { x: "left", y: "top", z: "bottom" } });
    expect(resizeMade).toHaveBeenLastCalledWith("replacing", 1, { tall: 5 }, [0, 1, 0]);
  });

  it("says the part is being written for as long as the resize runs, as the page and model_scale do", async () => {
    const host = app();
    const key = writingKey(host.state().project.id, 1);
    let during = false;
    resizeMade.mockImplementation(async () => {
      during = writing.has(key);
      return { how: "same", text: "" };
    });
    await runCommand("model_resize", { id: 1, width: 40 }, host);
    expect([during, writing.has(key)]).toEqual([true, false]);
  });

  it("says where nothing changed, and why where it could not", async () => {
    resizeMade.mockResolvedValueOnce({ how: "same", text: "Cuboid 1 is that size already: nothing changed." });
    expect(await run("model_resize", { id: 1, width: 80 })).toEqual({ how: "same", said: "Cuboid 1 is that size already: nothing changed." });
    resizeMade.mockRejectedValueOnce(new Error('"Cuboid 1" is not a cuboid or a cylinder made here.'));
    expect((await run("model_resize", { id: 1, width: 70 })).refused).toBe('Nothing was changed: "Cuboid 1" is not a cuboid or a cylinder made here.');
    expect((await run("model_resize", { id: 9, width: 70 })).refused).toContain("There is no model 9");
    expect((await run("model_resize", { id: 1 })).refused).toContain("Give a size");
  });
});
