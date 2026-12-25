// The view of one step's file on the 4th axis, against the core, where the page's copy of it is built (`npm run wasm`): the block the
// core gives for a step after a turn is the bar as it lies where the step stands, at a quarter angle and at a slant.

import { describe, expect, it } from "vitest";
import type { PlacedModel, Project, Step, StepSide, Tool } from "../core/types";
import { isSlantLie } from "./axisView";
import { partsInStock } from "./lookParts";
import { sizeOfStock } from "./lyingAt";
import { stepPreviewLie } from "./stepPreview";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the view of one step's file on the axis", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  const tool = (JSON.parse(wasm.starterLibrary()) as { tools: Tool[] }).tools.find((t) => t.kind === "flat_end")!;

  // All of the bar sticks out, and a chuck small enough that a facing of all of it is not refused.
  const bar = (shape: "rectangular" | "round", to: number): Project => {
    const turn: Step = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to } };
    const facing: Step = { id: "f", name: "Facing", material: "hardwood", regionIds: [], task: { type: "facing", above: 0, depth: 0.5, margin: 0, pattern: "raster", toolId: tool.id } };
    return {
      ...read,
      tools: [tool],
      machine: { ...read.machine, holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { axisBelowTop: 80, backY: -20, jaws: "none", jawsFace: 44, chuckDiameter: 8, tailstockDiameter: 70, clearance: 0.1 } },
      base: { ...read.base, thickness: 30, held: "axis", bar: shape, inChuck: 0 },
      steps: [turn, facing],
      design: { ...read.design!, width: 120, height: shape === "round" ? 30 : 44, scale: 1, mirror: false, regions: [], layers: undefined, models: [] },
    };
  };
  const seen = (project: Project) => {
    const preview = wasm.previewPart(JSON.stringify(project), "f", "pocket");
    const stock = (JSON.parse(preview.info) as { built: { stock: { width: number; height: number; thickness: number } } }).built.stock;
    preview.free();
    const side = (JSON.parse(wasm.stepSides(JSON.stringify(project))) as StepSide[]).find((s) => s.stepId === "f")!;
    return { stock, side };
  };

  it.each([
    [0, 44, 30],
    [90, 30, 44],
    [180, 44, 30],
    [30, 44 * Math.cos(Math.PI / 6) + 15, 22 + 30 * Math.cos(Math.PI / 6)],
  ])("is as deep and as high as the bar at %s degrees", (to, depth, high) => {
    const project = bar("rectangular", to);
    const { stock, side } = seen(project);
    expect([stock.height, stock.thickness]).toEqual([expect.closeTo(depth, 6), expect.closeTo(high, 6)]);
    expect(side.size).toEqual([stock.width, stock.height, stock.thickness].map((v) => expect.closeTo(v, 6)));
    expect(isSlantLie(stepPreviewLie(project, side))).toBe(to === 30);
  });

  it("is a block the bar's diameter deep and high for a round bar, at any angle", () => {
    for (const to of [90, 30]) {
      const { stock } = seen(bar("round", to));
      expect([stock.height, stock.thickness]).toEqual([30, 30]);
    }
  });

  it("turns a part with the bar at a slant, inside the block the core gives", () => {
    const project = bar("rectangular", 30);
    const { stock, side } = seen(project);
    const size = sizeOfStock(project.design!, project.base.thickness);
    const corner = { id: 1 as PlacedModel["id"], triangles: new Float32Array([0, 0, 0, 10, 0, 0, 0, 44, 30]), at: [0, 0, 0] as [number, number, number] };
    const [turned] = partsInStock([corner], side, [side], "f", size);
    for (let i = 0; i < 9; i += 3) {
      expect(turned.triangles[i + 1]).toBeGreaterThanOrEqual(-1e-4);
      expect(turned.triangles[i + 1]).toBeLessThanOrEqual(stock.height + 1e-4);
      expect(turned.triangles[i + 2]).toBeGreaterThanOrEqual(-1e-4);
      expect(turned.triangles[i + 2]).toBeLessThanOrEqual(stock.thickness + 1e-4);
    }
  });

  it("says nothing of the lie on the bed", () => {
    const { held: _held, bar: _bar, inChuck: _inChuck, ...base } = bar("rectangular", 30).base;
    expect(stepPreviewLie({ ...bar("rectangular", 30), base }, seen(bar("rectangular", 30)).side)).toBe("");
  });
});
