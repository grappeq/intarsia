// The places a build says after a turn, taken back into the drawing's frame: the rule by hand, and against the core's own build.

import { describe, expect, it } from "vitest";
import type { Built, BuiltTab, Project, Step, StepSide } from "../core/types";
import { drawnLie, drawnLieOfStep, firstBoard, isFirstLie, narrowBack, placedBoard, placesBack, pointBack, ringBack, tabBack, tabsOfFile } from "./lieFrame";
import type { Rot } from "../model/lie";

const board = { width: 60, height: 40 };
const diag = (x: number, y: number, z: number) => [[x, 0, 0], [0, y, 0], [0, 0, z]];
const ABOUT_Y = diag(-1, 1, -1);
const ABOUT_X = diag(1, -1, -1);
const BOTH = diag(-1, -1, 1);
const FIRST = diag(1, 1, 1);
/** Spun a quarter left on the bed (about Z by 90): h - y, x. */
const SPUN = [[0, -1, 0], [1, 0, 0], [0, 0, 1]];
/** Stood on its front edge (about X by 270): an edge up, which has no place in the drawing. */
const FRONT_UP = [[1, 0, 0], [0, 0, 1], [0, -1, 0]];

const signed = (ring: [number, number][]) => ring.reduce((sum, p, i) => sum + p[0] * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * p[1], 0) / 2;

describe("which way a lie turns the plan", () => {
  it("reads the lie from the rotation: a turn over, a half spin and a quarter spin all, none for an edge up", () => {
    expect(drawnLie(FIRST)).toEqual(FIRST);
    expect(drawnLie(ABOUT_Y)).toEqual(ABOUT_Y);
    expect(drawnLie(ABOUT_X)).toEqual(ABOUT_X);
    expect(drawnLie(BOTH)).toEqual(BOTH);
    expect(drawnLie(SPUN)).toEqual(SPUN);
    expect(drawnLie(FRONT_UP)).toBeNull();
  });

  it("takes a rotation not given, or empty, for the first lie, and one that is no lie for none", () => {
    expect(drawnLie(undefined)).toEqual(FIRST);
    expect(drawnLie([])).toEqual(FIRST);
    expect(drawnLie([[1, 0, 0], [0, 1, 0], [0, 0, -1]])).toBeNull();
  });

  it("is that of the step the sides name, the first lie for one they do not", () => {
    const side = (stepId: string, rotation: number[][]) => ({ stepId, rotation }) as StepSide;
    const sides = [side("a", FIRST), side("b", ABOUT_Y)];
    expect(drawnLieOfStep(sides, "b")).toEqual(ABOUT_Y);
    expect(isFirstLie(drawnLieOfStep(sides, "a")!)).toBe(true);
    expect(isFirstLie(drawnLieOfStep(sides, "new")!)).toBe(true);
  });
});

describe("places taken back", () => {
  it("about Y: x is w - x, y stays; about X: y is h - y; both: both", () => {
    expect(pointBack(ABOUT_Y, board, [10, 20])).toEqual([50, 20]);
    expect(pointBack(ABOUT_X, board, [10, 20])).toEqual([10, 20].map((v, i) => (i === 1 ? 40 - v : v)));
    expect(pointBack(BOTH, board, [10, 15])).toEqual([50, 25]);
    expect(pointBack(FIRST, board, [10, 15])).toEqual([10, 15]);
  });

  it("is its own inverse for a turn over", () => {
    for (const flips of [ABOUT_Y, ABOUT_X, BOTH]) {
      expect(pointBack(flips, board, pointBack(flips, board, [13, 7]))).toEqual([13, 7]);
    }
  });

  it("takes a point back from a quarter spin: the inverse of h - y, x", () => {
    // The material is 60 wide and 40 deep as it first lay; spun, it is 40 wide and 60 deep, and (x, y) of the drawing lies at (40 - y, x).
    expect(pointBack(SPUN, board, [30, 10])).toEqual([10, 10]);
    expect(pointBack(SPUN, board, [40, 60])).toEqual([60, 0]);
    expect(pointBack(SPUN, board, [0, 0])).toEqual([0, 40]);
  });

  it("keeps a ring's winding in a quarter spin, which is no mirror, and takes the file's board as it first lay", () => {
    const ring: [number, number][] = [[30, 10], [30, 20], [20, 20], [20, 10]];
    expect(ringBack(SPUN, board, ring).map(([x, y]) => [x, y])).toEqual([[10, 10], [20, 10], [20, 20], [10, 20]]);
    expect(Math.sign(signed(ringBack(SPUN, board, ring)))).toBe(Math.sign(signed(ring)));
    expect(firstBoard(SPUN, { width: 40, height: 60 })).toEqual({ width: 60, height: 40 });
    expect(firstBoard(ABOUT_Y, { width: 60, height: 40 })).toEqual({ width: 60, height: 40 });
    const tab: BuiltTab = { outline: [[30, 10], [30, 20], [20, 20]], at: [28, 14], placed: false };
    expect(tabsOfFile(SPUN, { width: 40, height: 60 }, [tab])[0].at).toEqual([14, 12]);
  });

  it("keeps the winding of a ring: a mirror turns the points' order over, a half turn leaves it", () => {
    const ring: [number, number][] = [[10, 10], [30, 10], [30, 20], [10, 20]];
    expect(signed(ring)).toBeGreaterThan(0);
    for (const flips of [ABOUT_Y, ABOUT_X, BOTH] as Rot[]) {
      const back = ringBack(flips, board, ring);
      expect(Math.sign(signed(back))).toBe(1);
      expect(Math.abs(signed(back))).toBeCloseTo(signed(ring));
    }
    // A mirror gives the same ring as a set of points, read the other way.
    expect(ringBack(ABOUT_Y, board, ring)).toEqual([[50, 20], [30, 20], [30, 10], [50, 10]]);
  });

  it("takes a tab's outline and middle, and leaves its being placed", () => {
    const tab: BuiltTab = { outline: [[10, 10], [14, 10], [14, 12], [10, 12]], at: [12, 11], placed: true };
    const back = tabBack(ABOUT_Y, board, tab);
    expect(back.at).toEqual([48, 11]);
    expect(back.placed).toBe(true);
    expect(back.outline).toHaveLength(4);
  });

  it("takes narrow stretches end by end", () => {
    expect(narrowBack(ABOUT_X, board, [[[1, 2], [3, 4]]])).toEqual([[[1, 38], [3, 36]]]);
  });

  it("changes nothing on the first lie, and gives nothing where the lie is not built", () => {
    const built = { stock: { width: 60, height: 40 }, tabs: [{ outline: [], at: [1, 2], placed: false }], narrow: [[[1, 2], [3, 4]]], cuttable: [[[0, 0], [1, 0], [1, 1]]] } as unknown as Built;
    expect(placesBack(FIRST, built, board)).toEqual({ tabs: built.tabs, narrow: built.narrow, cuttable: built.cuttable });
    expect(placesBack(null, built, board)).toBeNull();
    expect(placesBack(ABOUT_Y, built, board)!.tabs![0].at).toEqual([59, 2]);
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

  const spin = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", about: "z", angle: 90 } });
  const cases: [string, Step[], Rot][] = [
    ["a quarter spin left", [spin("t1")], SPUN],
    ["about Y", [turn("t1", "y")], ABOUT_Y],
    ["about X", [turn("t1", "x")], ABOUT_X],
    ["about Y and then X", [turn("t1", "y"), turn("t2", "x")], BOTH],
    ["about Y twice", [turn("t1", "y"), turn("t2", "y")], FIRST],
  ];

  it("has the tabs of a contour on its outline in the drawing's frame, as they were before the turn", () => {
    const before = project([cut("c")]);
    const first = built(before, "c");
    expect(first.tabs!.length).toBe(4);
    first.tabs!.forEach((tab) => expect(offOutline(tab.at)).toBeLessThan(0.05));
    for (const [name, turns, flips] of cases) {
      const after = project([...turns, cut("c")]);
      const sides = sidesOf(after);
      expect(drawnLieOfStep(sides, "c"), name).toEqual(flips);
      const lie = built(after, "c");
      const drawing = placedBoard(after.design!);
      const back = placesBack(drawnLieOfStep(sides, "c"), lie, drawing)!;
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
    const back = placesBack(drawnLieOfStep(sides, "c"), lie, placedBoard(after.design!))!;
    const first = built(before, "c");
    const extent = (rings: [number, number][][]) => {
      const all = rings.flat();
      return [Math.min(...all.map((p) => p[0])), Math.max(...all.map((p) => p[0])), Math.min(...all.map((p) => p[1])), Math.max(...all.map((p) => p[1]))].map((v) => Math.round(v * 100) / 100);
    };
    expect(extent(back.cuttable)).toEqual(extent(first.cuttable));
    expect(back.cuttable.map((r) => Math.sign(signed(r)))).toEqual(lie.cuttable.map((r) => Math.sign(signed(r))));
  });
});
