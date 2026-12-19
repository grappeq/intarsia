// The places a build says after a turn, taken back into the drawing's frame: the rule by hand, and against the core's own build.

import { describe, expect, it } from "vitest";
import type { Built, BuiltTab, Project, Step, StepSide } from "../core/types";
import { flipsOf, flipsOfStep, isFirstLie, narrowBack, placedBoard, placesBack, pointBack, ringBack, tabBack, type Flips } from "./lieFrame";

const board = { width: 60, height: 40 };
const diag = (x: number, y: number, z: number) => [[x, 0, 0], [0, y, 0], [0, 0, z]];
const ABOUT_Y = diag(-1, 1, -1);
const ABOUT_X = diag(1, -1, -1);
const BOTH = diag(-1, -1, 1);
const FIRST = diag(1, 1, 1);

const signed = (ring: [number, number][]) => ring.reduce((sum, p, i) => sum + p[0] * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * p[1], 0) / 2;

describe("which way a lie turns the plan", () => {
  it("reads the flips from the rotation, as the core's plan_flips does", () => {
    expect(flipsOf(FIRST)).toEqual({ x: false, y: false });
    expect(flipsOf(ABOUT_Y)).toEqual({ x: true, y: false });
    expect(flipsOf(ABOUT_X)).toEqual({ x: false, y: true });
    expect(flipsOf(BOTH)).toEqual({ x: true, y: true });
  });

  it("takes a rotation not given, or empty, for the first lie, and one that is no turn over for none", () => {
    expect(flipsOf(undefined)).toEqual({ x: false, y: false });
    expect(flipsOf([])).toEqual({ x: false, y: false });
    expect(flipsOf([[0, 1, 0], [-1, 0, 0], [0, 0, 1]])).toBeNull();
  });

  it("is that of the step the sides name, the first lie for one they do not", () => {
    const side = (stepId: string, rotation: number[][]) => ({ stepId, rotation }) as StepSide;
    const sides = [side("a", FIRST), side("b", ABOUT_Y)];
    expect(flipsOfStep(sides, "b")).toEqual({ x: true, y: false });
    expect(isFirstLie(flipsOfStep(sides, "a")!)).toBe(true);
    expect(isFirstLie(flipsOfStep(sides, "new")!)).toBe(true);
  });
});

describe("places taken back", () => {
  it("about Y: x is w - x, y stays; about X: y is h - y; both: both", () => {
    expect(pointBack({ x: true, y: false }, board, [10, 20])).toEqual([50, 20]);
    expect(pointBack({ x: false, y: true }, board, [10, 20])).toEqual([10, 20].map((v, i) => (i === 1 ? 40 - v : v)));
    expect(pointBack({ x: true, y: true }, board, [10, 15])).toEqual([50, 25]);
    expect(pointBack({ x: false, y: false }, board, [10, 15])).toEqual([10, 15]);
  });

  it("is its own inverse", () => {
    for (const flips of [{ x: true, y: false }, { x: false, y: true }, { x: true, y: true }]) {
      expect(pointBack(flips, board, pointBack(flips, board, [13, 7]))).toEqual([13, 7]);
    }
  });

  it("keeps the winding of a ring: a mirror turns the points' order over, a half turn leaves it", () => {
    const ring: [number, number][] = [[10, 10], [30, 10], [30, 20], [10, 20]];
    expect(signed(ring)).toBeGreaterThan(0);
    for (const flips of [{ x: true, y: false }, { x: false, y: true }, { x: true, y: true }] as Flips[]) {
      const back = ringBack(flips, board, ring);
      expect(Math.sign(signed(back))).toBe(1);
      expect(Math.abs(signed(back))).toBeCloseTo(signed(ring));
    }
    // A mirror gives the same ring as a set of points, read the other way.
    expect(ringBack({ x: true, y: false }, board, ring)).toEqual([[50, 20], [30, 20], [30, 10], [50, 10]]);
  });

  it("takes a tab's outline and middle, and leaves its being placed", () => {
    const tab: BuiltTab = { outline: [[10, 10], [14, 10], [14, 12], [10, 12]], at: [12, 11], placed: true };
    const back = tabBack({ x: true, y: false }, board, tab);
    expect(back.at).toEqual([48, 11]);
    expect(back.placed).toBe(true);
    expect(back.outline).toHaveLength(4);
  });

  it("takes narrow stretches end by end", () => {
    expect(narrowBack({ x: false, y: true }, board, [[[1, 2], [3, 4]]])).toEqual([[[1, 38], [3, 36]]]);
  });

  it("changes nothing on the first lie, and gives nothing where the lie is not built", () => {
    const built = { stock: { width: 60, height: 40 }, tabs: [{ outline: [], at: [1, 2], placed: false }], narrow: [[[1, 2], [3, 4]]], cuttable: [[[0, 0], [1, 0], [1, 1]]] } as unknown as Built;
    expect(placesBack({ x: false, y: false }, built, board)).toEqual({ tabs: built.tabs, narrow: built.narrow, cuttable: built.cuttable });
    expect(placesBack(null, built, board)).toBeNull();
    expect(placesBack({ x: true, y: false }, built, board)!.tabs![0].at).toEqual([59, 2]);
  });

  it("works on the drawing as placed on the stock", () => {
    expect(placedBoard({ width: 50, height: 20, scale: 2 })).toEqual({ width: 100, height: 40 });
  });
});

// Against the core's own build, where the page's copy of the core is built (`npm run wasm`).
interface Files {
  existsSync(path: URL): boolean;
  readFileSync(path: URL): Uint8Array;
  readFileSync(path: URL, encoding: "utf8"): string;
}
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v21-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("against the core's own build", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  const turn = (id: string, about: "x" | "y"): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", about, angle: 180 } });
  /** A contour on the square, the tool on its outline, with four tabs put where they are wanted. */
  const cut = (id: string): Step =>
    ({
      id,
      name: id,
      material: "hardwood",
      regionIds: [0],
      task: {
        type: "contour",
        side: "on",
        depth: 5,
        tabs: true,
        tabsBy: "hand",
        tabsAt: [0.3, 1.5, 2.6, 3.4].map((at) => ({ shape: 0, at })),
        toolId: "t-endmill",
      },
    }) as unknown as Step;

  function project(steps: Step[]): Project {
    const read = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
    return { ...read, steps };
  }
  const sidesOf = (p: Project): StepSide[] => JSON.parse(wasm.stepSides(JSON.stringify({ ...p, design: null })));
  function built(p: Project, id: string): Built {
    const preview = wasm.previewPart(JSON.stringify(p), id, "pocket");
    try {
      return JSON.parse(preview.info).built as Built;
    } finally {
      preview.free();
    }
  }

  /** How far a point is from the square's outline, mm. */
  const offOutline = (p: [number, number]) => {
    const ring = [[10, 10], [40, 10], [40, 40], [10, 40]];
    return Math.min(
      ...ring.map((a, i) => {
        const b = ring[(i + 1) % 4];
        const t = Math.max(0, Math.min(1, ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / ((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2)));
        return Math.hypot(p[0] - (a[0] + t * (b[0] - a[0])), p[1] - (a[1] + t * (b[1] - a[1])));
      }),
    );
  };

  const cases: [string, Step[], Flips][] = [
    ["about Y", [turn("t1", "y")], { x: true, y: false }],
    ["about X", [turn("t1", "x")], { x: false, y: true }],
    ["about Y and then X", [turn("t1", "y"), turn("t2", "x")], { x: true, y: true }],
    ["about Y twice", [turn("t1", "y"), turn("t2", "y")], { x: false, y: false }],
  ];

  it("has the tabs of a contour on its outline in the drawing's frame, as they were before the turn", () => {
    const before = project([cut("c")]);
    const first = built(before, "c");
    expect(first.tabs!.length).toBe(4);
    first.tabs!.forEach((tab) => expect(offOutline(tab.at)).toBeLessThan(0.05));
    for (const [name, turns, flips] of cases) {
      const after = project([...turns, cut("c")]);
      const sides = sidesOf(after);
      expect(flipsOfStep(sides, "c"), name).toEqual(flips);
      const lie = built(after, "c");
      const drawing = placedBoard(after.design!);
      const back = placesBack(flipsOfStep(sides, "c"), lie, drawing)!;
      expect(back.tabs!.length, name).toBe(4);
      // The turned build's tabs are where the turn puts them, not where they are drawn, unless nothing is turned.
      if (!isFirstLie(flips)) expect(lie.tabs!.some((t) => offOutline(t.at) > 1), name).toBe(true);
      back.tabs!.forEach((tab) => {
        expect(offOutline(tab.at), name).toBeLessThan(0.05);
        tab.outline.forEach((q) => expect(offOutline(q), name).toBeLessThan(3));
      });
      // The same places as before the turn, one for one.
      const key = (t: BuiltTab) => `${t.at[0].toFixed(2)},${t.at[1].toFixed(2)}`;
      expect(back.tabs!.map(key).sort(), name).toEqual(first.tabs!.map(key).sort());
    }
  });

  it("has the outline a step cuts back where the shape is drawn", () => {
    const before = project([cut("c")]);
    const after = project([turn("t1", "y"), cut("c")]);
    const sides = sidesOf(after);
    const lie = built(after, "c");
    const back = placesBack(flipsOfStep(sides, "c"), lie, placedBoard(after.design!))!;
    const first = built(before, "c");
    const extent = (rings: [number, number][][]) => {
      const all = rings.flat();
      return [Math.min(...all.map((p) => p[0])), Math.max(...all.map((p) => p[0])), Math.min(...all.map((p) => p[1])), Math.max(...all.map((p) => p[1]))].map((v) => Math.round(v * 100) / 100);
    };
    expect(extent(back.cuttable)).toEqual(extent(first.cuttable));
    expect(back.cuttable.map((r) => Math.sign(signed(r)))).toEqual(lie.cuttable.map((r) => Math.sign(signed(r))));
  });
});
