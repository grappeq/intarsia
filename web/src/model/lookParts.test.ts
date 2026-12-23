// The parts in a stock view at a slant, held against the core's own shapes of that angle, where the page's copy of the core is built
// (`npm run wasm`): the turned part fills the box of the outline the core finds, across, up and down.

import { describe, expect, it } from "vitest";
import type { PlacedModel, Project, Step, StepSide } from "../core/types";
import { blockPart } from "./edgeMesh";
import { partsInStock } from "./lookParts";
import type { Shown } from "./shown";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

/** The box round every corner of the parts as they are shown: [x, y, z] lows and highs. */
function box(parts: readonly Shown[]): [number[], number[]] {
  const low = [Infinity, Infinity, Infinity];
  const high = [-Infinity, -Infinity, -Infinity];
  for (const { triangles, at } of parts) {
    for (let i = 0; i < triangles.length; i++) {
      low[i % 3] = Math.min(low[i % 3], triangles[i] + at[i % 3]);
      high[i % 3] = Math.max(high[i % 3], triangles[i] + at[i % 3]);
    }
  }
  return [low, high];
}

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("a part in the stock at a slant", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  const { mesh, faces } = blockPart(20, 14, 18, { back: [8, 3, 13, 8, 5] });
  const placed: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [20, 15], lift: 6, size: [20, 14, 18] };
  const part: Shown = { id: 1, triangles: mesh, at: [20, 15, 6] };

  for (const [bar, angle] of [["rectangular", 30], ["rectangular", 210], ["rectangular", 292.5], ["round", 45]] as const) {
    it(`fills the box of the core's outline of it, ${bar} bar at ${angle}°`, () => {
      const thickness = bar === "round" ? 44 : 30;
      const turn: Step = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: angle } };
      const project: Project = {
        ...read,
        base: { ...read.base, thickness, held: "axis", bar },
        steps: [turn],
        design: { ...read.design!, width: 70, height: 44, scale: 1, mirror: false, regions: [], layers: undefined, models: [placed] },
      };
      const sides: StepSide[] = JSON.parse(wasm.stepSides(JSON.stringify(project)));
      const turned = partsInStock([part], sides[0], sides, "t", [70, 44, thickness]);
      const found = JSON.parse(wasm.modelFeaturesOfAngle(mesh, JSON.stringify(placed), JSON.stringify(faces), JSON.stringify(project), angle));
      const outline = found.shapes.find((s: { feature: { kind: string } }) => s.feature.kind === "outline");
      const xs = outline.outer.map((p: number[]) => p[0]);
      const ys = outline.outer.map((p: number[]) => p[1]);
      const tops = found.shapes.map((s: { feature: { top?: number } }) => s.feature.top ?? -Infinity);
      const [low, high] = box(turned);
      expect([low[0], high[0]]).toEqual([expect.closeTo(Math.min(...xs), 3), expect.closeTo(Math.max(...xs), 3)]);
      expect([low[1], high[1]]).toEqual([expect.closeTo(Math.min(...ys), 3), expect.closeTo(Math.max(...ys), 3)]);
      expect(low[2]).toBeCloseTo(outline.feature.floor, 3);
      expect(high[2]).toBeCloseTo(Math.max(...tops), 3);
    });
  }
});

describe("a part in the stock where the page has nothing to turn it by", () => {
  const side: StepSide = { stepId: "s", side: 2, sideName: "side 2", face: null, stretch: 1, lie: null, rotation: [[1, 0, 0], [0, 0.8, -0.6], [0, 0.6, 0.8]] };
  const parts: Shown[] = [{ id: 1, triangles: new Float32Array(9), at: [0, 0, 0] }];
  it("is none at a slant without the core's size", () => {
    expect(partsInStock(parts, side, [side], "s", [70, 44, 30])).toEqual([]);
  });
  it("is as it lay for a step of the first lie, the same list", () => {
    const first: StepSide = { ...side, face: "top", rotation: [[1, 0, 0], [0, 1, 0], [0, 0, 1]] };
    expect(partsInStock(parts, first, [first], "s", [70, 44, 30])).toBe(parts);
    expect(partsInStock(parts, null, [], undefined, [70, 44, 30])).toBe(parts);
  });
});
