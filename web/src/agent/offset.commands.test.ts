// An agent offsetting shapes, run against the app's own reducer. The core's
// offset is stood in for: boxes grown or shrunk, sharp at the corners, which
// is enough to tell what the command does with what the core gives.

import { beforeEach, describe, expect, it, vi } from "vitest";

type Area = { outer: [number, number][]; holes: [number, number][][] };
const asked = vi.hoisted(() => ({
  offset: null as null | ((shapes: Area[], delta: number) => Area[][]),
  calls: [] as { shapes: Area[]; delta: number }[],
}));

vi.mock("../core/client", () => ({
  core: {
    call: (method: string, shapes: Area[], delta: number) => {
      if (method !== "offsetShapes" || !asked.offset) return Promise.reject(new Error("no core in a test"));
      asked.calls.push({ shapes, delta });
      return Promise.resolve(asked.offset(shapes, delta));
    },
  },
}));

import type { Design, Project, Ring } from "../core/types";
import { newStep } from "../state/model";
import { moveShapes } from "../state/arrange";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const square = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const hole = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [...square(x0, y0, x1, y1)].reverse();

function box(ring: Ring): [number, number, number, number] {
  const xs = ring.map((p) => p[0]);
  const ys = ring.map((p) => p[1]);
  return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
}

/** Each shape's box moved out by `delta`, its holes' boxes in by it; what closes is gone. */
function boxes(shapes: Area[], delta: number): Area[][] {
  return shapes.map(({ outer, holes }) => {
    const [x0, y0, x1, y1] = box(outer);
    if (x1 - x0 + 2 * delta <= 0 || y1 - y0 + 2 * delta <= 0) return [];
    const kept = holes.flatMap((h) => {
      const [a, b, c, d] = box(h);
      return c - a - 2 * delta > 0 && d - b - 2 * delta > 0 ? [hole(a + delta, b + delta, c - delta, d - delta)] : [];
    });
    return [{ outer: square(x0 - delta, y0 - delta, x1 + delta, y1 + delta), holes: kept }];
  });
}

beforeEach(() => {
  asked.offset = boxes;
  asked.calls = [];
});

/**
 * A stock 200 by 100: a frame (0) with a square hole, a square (1), an open line (2), and a part (model 1) whose outline is
 * shape 3, on the part's own layer. A pocket step uses the square. Layers 2 and 4, locked, hold nothing.
 */
function app(scale = 1): Host & { now(): AppState } {
  const design: Design = {
    sourceName: "",
    width: 200,
    height: 100,
    scale,
    mirror: false,
    layers: [
      { id: 0, name: "Layer 1" },
      { id: 2, name: "Top" },
      { id: 4, name: "Kept", locked: true },
      { id: 5, name: "Part", model: 1, locked: true },
    ],
    models: [{ id: 1, fingerprint: "f".repeat(64), name: "part.step", up: "+z", at: [140, 20], size: [40, 40, 5] }],
    regions: [
      { id: 0, outer: square(10, 10, 50, 50), holes: [hole(20, 20, 40, 40)] },
      { id: 1, outer: square(60, 10, 80, 30), holes: [] },
      { id: 2, outer: [[90, 10], [90, 50]], holes: [], open: true },
      { id: 3, layer: 5, outer: square(140, 20, 180, 60), holes: [], feature: { model: 1, key: "outline", kind: "outline", floor: 0 } },
    ],
  };
  const pocket = { ...newStep("pocket", [1], [], initial.project.setup), id: "pocket", name: "Pocket" };
  let state: AppState = { ...initial, ready: true, project: { ...initial.project, design, steps: [pocket] } as Project };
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

const regions = (host: { now(): AppState }) => host.now().project.design!.regions;

describe("an agent offsetting shapes", () => {
  it("adds a shape grown outwards, its hole shrunk, beside the original, in one undo step", async () => {
    const host = app();
    const before = regions(host);
    const got = await run(host, "shapes_offset", { ids: [0], distance: 2 });
    expect(got.shapes).toEqual([{ id: 4, from: 0, x: 8, y: 8, width: 44, height: 44, holes: 1, inlay: null }]);
    expect(got.vanished).toBeUndefined();
    expect(regions(host).slice(0, 4)).toEqual(before);
    expect(regions(host)[4].holes).toEqual([hole(22, 22, 38, 38)]);
    expect(host.now().undo).toHaveLength(1);
    await run(host, "history_undo", {});
    expect(regions(host)).toEqual(before);
  });

  it("shrinks inwards, its hole grown, and a hole that closes going outwards is gone", async () => {
    const host = app();
    const inwards = await run(host, "shapes_offset", { ids: [0], distance: -1 });
    expect(inwards.shapes[0]).toMatchObject({ x: 11, y: 11, width: 38, height: 38, holes: 1 });
    expect(regions(host)[4].holes).toEqual([hole(19, 19, 41, 41)]);
    const closed = await run(host, "shapes_offset", { ids: [0], distance: 12 });
    expect(closed.shapes[0]).toMatchObject({ holes: 0 });
  });

  it("offsets each shape on its own and asks the core in the drawing's millimetres", async () => {
    const host = app(2);
    const got = await run(host, "shapes_offset", { ids: [0, 1], distance: 4 });
    expect(asked.calls).toHaveLength(1);
    expect(asked.calls[0].delta).toBe(2);
    expect(asked.calls[0].shapes).toHaveLength(2);
    expect(got.shapes.map((s: { id: number; from: number }) => [s.id, s.from])).toEqual([
      [4, 0],
      [5, 1],
    ]);
  });

  it("gives a shape for each piece of one that splits, and names one of which nothing is left", async () => {
    const host = app();
    asked.offset = (shapes) =>
      shapes.map((_, i) =>
        i === 0
          ? [
              { outer: square(12, 12, 18, 48), holes: [] },
              { outer: square(42, 12, 48, 48), holes: [] },
            ]
          : [],
      );
    const got = await run(host, "shapes_offset", { ids: [0, 1], distance: -2 });
    expect(got.shapes.map((s: { id: number; from: number }) => [s.id, s.from])).toEqual([
      [4, 0],
      [5, 0],
    ]);
    expect(got.vanished).toEqual([1]);
    expect(host.now().undo).toHaveLength(1);
  });

  it("refuses when nothing at all is left, and changes nothing", async () => {
    const host = app();
    const before = host.now().project;
    const got = await run(host, "shapes_offset", { ids: [1], distance: -15 });
    expect(got.refused).toBe("Nothing is left of shape 1 at 15 mm inwards. Nothing was changed.");
    expect(host.now().project).toBe(before);
    expect(host.now().undo).toHaveLength(0);
  });

  it("refuses a distance of 0, an open line and a shape that is not there", async () => {
    const host = app();
    const before = host.now().project;
    expect((await run(host, "shapes_offset", { ids: [1], distance: 0 })).refused).toBe("distance must not be 0: positive offsets outwards, negative inwards.");
    expect((await run(host, "shapes_offset", { ids: [1, 2], distance: 1 })).refused).toBe("Shape 2 is an open line: it has no inside to offset.");
    expect((await run(host, "shapes_offset", { ids: [9], distance: 1 })).refused).toContain("The drawing has no shape 9");
    expect((await run(host, "shapes_offset", { ids: [1] })).refused).toBeDefined();
    expect(host.now().project).toBe(before);
    expect(asked.calls).toHaveLength(0);
  });

  it("offsets a part's shape into a drawn one, on a layer that is drawn on, and leaves the part's alone", async () => {
    const host = app();
    const before = regions(host)[3];
    const got = await run(host, "shapes_offset", { ids: [3], distance: 3 });
    expect(got.shapes[0]).toEqual({ id: 4, from: 3, x: 137, y: 17, width: 46, height: 46, holes: 0, inlay: null });
    const made = regions(host)[4];
    expect(made.feature).toBeUndefined();
    expect(made.layer).toBeUndefined();
    expect(regions(host)[3]).toBe(before);
    // Drawn, it is moved by hand as any drawn shape is.
    expect((await run(host, "shapes_move", { ids: [4], dx: 1, dy: 0 })).shapes[0].x).toBe(138);
  });

  it("says when the core fails, and changes nothing", async () => {
    const host = app();
    asked.offset = () => {
      throw new Error("bad shapes data");
    };
    const got = await run(host, "shapes_offset", { ids: [1], distance: 1 });
    expect(got.refused).toBe("The shapes could not be offset: bad shapes data");
    expect(host.now().undo).toHaveLength(0);
  });

  it("puts the new shapes on the layer the page draws on, whatever layer the original is on, and not on a locked one", async () => {
    const host = app();
    await host.apply({ type: "setActiveLayer", id: 2 });
    const top = await run(host, "shapes_offset", { ids: [0, 3], distance: 1 });
    expect(top.shapes.map((s: { id: number }) => regions(host).find((r) => r.id === s.id)!.layer)).toEqual([2, 2]);
    await host.apply({ type: "setActiveLayer", id: 4 });
    const before = host.now().project;
    expect((await run(host, "shapes_offset", { ids: [1], distance: 1 })).refused).toBe('The layer "Kept" is locked. Choose another layer to draw on, or unlock it.');
    expect(host.now().project).toBe(before);
  });

  it("names the layer the new shapes went on: the first that can be drawn on when none is chosen, else the one chosen", async () => {
    const host = app();
    expect((await run(host, "shapes_offset", { ids: [1], distance: 1 })).layer).toEqual({ id: 0, name: "Layer 1" });
    await host.apply({ type: "setActiveLayer", id: 2 });
    expect((await run(host, "shapes_offset", { ids: [1], distance: 1 })).layer).toEqual({ id: 2, name: "Top" });
  });

  it("refuses a distance past 1000 mm either way, before the core is asked", async () => {
    const host = app();
    expect((await run(host, "shapes_offset", { ids: [1], distance: 1e200 })).refused).toContain("1000 or less");
    expect((await run(host, "shapes_offset", { ids: [1], distance: -1001 })).refused).toContain("-1000 or more");
    expect(asked.calls).toHaveLength(0);
    expect((await run(host, "shapes_offset", { ids: [1], distance: 1000 })).shapes).toHaveLength(1);
  });

  it("does not say nothing is left of a shape grown outwards whose outline crosses itself", async () => {
    const host = app();
    const bowtie = await run(host, "shape_add", { shape: "outline", points: [[100, 70], [110, 80], [110, 70], [100, 80]] });
    const id = bowtie.shape.id as number;
    // The core gives nothing for it, as it does for a bowtie grown.
    asked.offset = (shapes, delta) => boxes(shapes, delta).map((each, i) => (i === shapes.length - 1 ? [] : each));
    expect((await run(host, "shapes_offset", { ids: [id], distance: 1 })).refused).toBe(`Shape ${id} could not be offset: its outline crosses itself. Nothing was changed.`);
    const both = await run(host, "shapes_offset", { ids: [1, id], distance: 1 });
    expect(both.shapes).toHaveLength(1);
    expect(both.notOffset).toEqual([{ id, why: "its outline crosses itself" }]);
    expect(both.vanished).toBeUndefined();
  });

  it("changes nothing and says so when a shape is moved while the core works", async () => {
    const host = app();
    asked.offset = (shapes, delta) => {
      void host.apply({ type: "editDrawing", update: (p) => ({ ...p, design: moveShapes(p.design!, [1], 1, 0) }) });
      return boxes(shapes, delta);
    };
    const undo = host.now().undo.length;
    const got = await run(host, "shapes_offset", { ids: [1], distance: 1 });
    expect(got.refused).toBe("Shape 1 was changed or taken away while being offset. Nothing was changed.");
    expect(regions(host)).toHaveLength(4);
    expect(host.now().undo.length).toBe(undo + 1);
  });
});
