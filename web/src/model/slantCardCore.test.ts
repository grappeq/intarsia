// The part's card of a side at a slant, on the core's own check, where the page's copy of the core is built (`npm run wasm`): a side it
// checked and found nothing on says so, one it cut into says the cut, one it names as not checked is never called clean. Each row of
// that side names the angle.

import { describe, expect, it } from "vitest";
import type { PlacedModel, Project, Step, StockTimeline, Tool } from "../core/types";
import { blockPart } from "./edgeMesh";
import { cardOf } from "./partCard";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the part's card of a side at a slant, on the core's check", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));

  // A block 20 by 14 by 8 lying about the bar's axis, its top level once the bar is at 30: only then does a facing down to that top
  // leave nothing over it and take nothing of it.
  const [c, sin] = [Math.cos(Math.PI / 6), Math.sin(Math.PI / 6)];
  const mesh = Float32Array.from(blockPart(20, 14, 8, {}).mesh);
  for (let i = 0; i < mesh.length; i += 3) {
    const [y, z] = [mesh[i + 1] - 7, mesh[i + 2] - 4];
    mesh[i + 1] = y * c + z * sin;
    mesh[i + 2] = z * c - y * sin;
  }
  const size = [20, 14 * c + 8 * sin, 14 * sin + 8 * c] as const;
  for (let i = 0; i < mesh.length; i += 3) {
    mesh[i + 1] += size[1] / 2;
    mesh[i + 2] += size[2] / 2;
  }
  // The bar is 44 wide and 30 thick, its axis in the middle of that; the top of the block is 4 above the axis at 30.
  const model: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [8, 22 - size[1] / 2], lift: 15 - size[2] / 2, size: [...size] };
  const toTop = 22 * sin + 15 * c - 4;
  const found = (JSON.parse(wasm.starterLibrary()) as { tools: Tool[] }).tools.find((t) => t.kind === "flat_end")!;
  const tool: Tool = { ...found, diameter: 10, fluteLength: 23, length: 25, cutting: found.cutting.map((row) => ({ ...row, stepdown: 8, stepover: 8, stepoverUnit: "mm" as const })) };
  const turn: Step = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: 30 } };

  /** `mapsFor` "all": the part's maps of the list; "first": those of the list without its turn, so that the slant's is missing. */
  function card(depth: number, part: PlacedModel = model, mapsFor: "all" | "first" = "all") {
    const facing: Step = { id: "f", name: "Face 30", material: "hardwood", regionIds: [], task: { type: "facing", above: 0, depth, margin: 0, pattern: "raster", toolId: tool.id } };
    const project: Project = {
      ...read,
      base: { ...read.base, thickness: 30, held: "axis", inChuck: 0 },
      tools: [tool],
      machine: { ...read.machine, holderDiameter: 10, holderHeight: 10, spindleDiameter: 10, axis: { axisBelowTop: 90, backY: -20, jaws: "none", jawsFace: 44, chuckDiameter: 1, tailstockDiameter: 1, clearance: 0.1 } },
      steps: [turn, facing],
      design: { ...read.design!, width: 36, height: 44, scale: 1, mirror: false, regions: [], layers: undefined, models: [part] },
    };
    const text = JSON.stringify(project);
    wasm.modelMap(mesh, JSON.stringify(part), mapsFor === "all" ? text : JSON.stringify({ ...project, steps: [] }));
    const timeline = wasm.stockTimeline(text);
    const result = JSON.parse(timeline.info) as StockTimeline;
    timeline.free();
    expect(result.steps.find((s) => s.stepId === "f")!.errors).toEqual([]);
    const said = cardOf({ project, result }, project, part);
    if (said.state !== "checked") throw new Error(said.state);
    const slant = result.models![0].sides!.find((s) => s.face === null)!;
    return { rows: said.lines.map((line) => line.text), number: slant.side };
  }

  it("says a side clear of the part is as the part has it", () => {
    const { rows, number } = card(toTop);
    expect(rows).toContain(`Side ${number} at 30° · As the part has it`);
  });

  it("says the cut on a side that reaches the part, and does not call it clean", () => {
    const { rows, number } = card(toTop + 2);
    expect(rows.some((row) => row.startsWith(`Side ${number} at 30° · Cut `))).toBe(true);
    expect(rows).not.toContain(`Side ${number} at 30° · As the part has it`);
  });

  it("does not call a side clean while material stands over the part", () => {
    const { rows, number } = card(toTop - 3);
    expect(rows.some((row) => row.startsWith(`Side ${number} at 30° · Material left`))).toBe(true);
    expect(rows).not.toContain(`Side ${number} at 30° · As the part has it`);
  });

  it("does not call a side clean where the part as seen from its slant is not at hand", () => {
    // A part under another fingerprint: the core keeps the maps made above.
    const { rows, number } = card(toTop, { ...model, fingerprint: "1".repeat(64) }, "first");
    expect(rows).toContain(`Side ${number} at 30° · Not checked: the part or the bar as seen from there was not at hand`);
    expect(rows).not.toContain(`Side ${number} at 30° · As the part has it`);
  });
});
