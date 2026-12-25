// The marks on a slant's page, on the core's own check, where the page's copy of the core is built (`npm run wasm`): each lands inside
// the page of that angle, a cut's where the cut was made, and no other angle's page has it.

import { describe, expect, it } from "vitest";
import type { PlacedModel, Project, Step, StockTimeline, Tool } from "../core/types";
import { blockPart } from "./edgeMesh";
import { slantMarks } from "./slantMarks";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the marks on a slant's page, on the core's check", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));

  // A block of 12 by 14 by 8, off the middle of the page both ways so that a mirrored mark is told apart: from X 3 to 15, and 9 to one
  // side of the bar's axis across its top, which is level once the bar is at 30.
  const aside = 9;
  const [c, sin] = [Math.cos(Math.PI / 6), Math.sin(Math.PI / 6)];
  const mesh = Float32Array.from(blockPart(12, 14, 8, {}).mesh);
  for (let i = 0; i < mesh.length; i += 3) {
    const [y, z] = [mesh[i + 1] - 7 + aside, mesh[i + 2] - 4];
    mesh[i + 1] = y * c + z * sin;
    mesh[i + 2] = z * c - y * sin;
  }
  const size = [12, 14 * c + 8 * sin, 14 * sin + 8 * c] as const;
  // From about the axis to from the block's own lowest corner.
  for (let i = 0; i < mesh.length; i += 3) {
    mesh[i + 1] += size[1] / 2 - aside * c;
    mesh[i + 2] += size[2] / 2 + aside * sin;
  }
  const model: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [3, 22 - size[1] / 2 + aside * c], lift: 15 - size[2] / 2 - aside * sin, size: [...size] };
  const toTop = 22 * sin + 15 * c - 4;
  const found = (JSON.parse(wasm.starterLibrary()) as { tools: Tool[] }).tools.find((t) => t.kind === "flat_end")!;
  const tool: Tool = { ...found, diameter: 10, fluteLength: 23, length: 25, cutting: found.cutting.map((row) => ({ ...row, stepdown: 8, stepover: 8, stepoverUnit: "mm" as const })) };
  const turn: Step = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: 30 } };

  function run(depth: number) {
    const facing: Step = { id: "f", name: "Face 30", material: "hardwood", regionIds: [], task: { type: "facing", above: 0, depth, margin: 0, pattern: "raster", toolId: tool.id } };
    const project: Project = {
      ...read,
      base: { ...read.base, thickness: 30, held: "axis", inChuck: 0 },
      tools: [tool],
      machine: { ...read.machine, holderDiameter: 10, holderHeight: 10, spindleDiameter: 10, axis: { axisBelowTop: 90, backY: -20, jaws: "none", jawsFace: 44, chuckDiameter: 1, tailstockDiameter: 1, clearance: 0.1 } },
      steps: [turn, facing],
      design: { ...read.design!, width: 36, height: 44, scale: 1, mirror: false, regions: [], layers: undefined, models: [model] },
    };
    const text = JSON.stringify(project);
    wasm.modelMap(mesh, JSON.stringify(model), text);
    const timeline = wasm.stockTimeline(text);
    const result = JSON.parse(timeline.info) as StockTimeline;
    timeline.free();
    expect(result.steps.find((s) => s.stepId === "f")!.errors).toEqual([]);
    const side = result.steps.find((s) => s.stepId === "f")!.side!;
    return { project, result, side, held: { project, result } };
  }

  it("marks a cut inside the page, over the part where it was made", () => {
    const { project, side, held } = run(toTop + 2);
    const marks = slantMarks(held, project, 30);
    const cut = marks.filter((mark) => mark.text.includes("Cut "));
    expect(cut.length).toBeGreaterThan(0);
    const [width, depth] = side.size!;
    for (const mark of marks) {
      expect(mark.x).toBeGreaterThan(0);
      expect(mark.x).toBeLessThan(width);
      expect(mark.y).toBeGreaterThan(0);
      expect(mark.y).toBeLessThan(depth);
    }
    // The part lies from X 3 to 15, and across the page from 2 to 16 behind its middle; the facing is over all of it. A mark mirrored
    // either way would be outside.
    for (const mark of cut) {
      expect(mark.x).toBeGreaterThanOrEqual(3);
      expect(mark.x).toBeLessThanOrEqual(15);
      expect(mark.y - depth / 2).toBeGreaterThanOrEqual(aside - 7.2);
      expect(mark.y - depth / 2).toBeLessThanOrEqual(aside + 7.2);
      expect(mark.text).toContain("at 30°");
      expect(mark.text).toContain('"Face 30": up to 2 mm');
    }
  });

  it("marks material left, and nothing where the side is as the part has it", () => {
    const left = run(toTop - 3);
    expect(slantMarks(left.held, left.project, 30).map((m) => m.text)).toEqual([expect.stringContaining("Material left")]);
    const clean = run(toTop);
    expect(slantMarks(clean.held, clean.project, 30)).toEqual([]);
  });

  it("marks nothing on another angle's page, a quarter angle's, or of a project since changed", () => {
    const { project, held } = run(toTop + 2);
    for (const angle of [31, 210, 0, 90]) expect(slantMarks(held, project, angle)).toEqual([]);
    expect(slantMarks(held, { ...project }, 30)).toEqual([]);
    expect(slantMarks(null, project, 30)).toEqual([]);
    // The same angle said the other way round.
    expect(slantMarks(held, project, -330).length).toBeGreaterThan(0);
  });
});
