// The walls of a bar on the axis against the core, where the page's copy of it is built (`npm run wasm`): a hole drilled into the face
// first at the front, off the middle along the bar and up it, is at that place on the wall that face is drawn on, and at no other.

import { describe, expect, it } from "vitest";
import type { PlacedModel, Project, Step, StockTimeline, Tool } from "../core/types";
import { createUndersideKeeper } from "./undersides";
import { blockPart } from "./edgeMesh";
import { shapesOfFace } from "./features";
import { lieOf } from "./lying";
import { askLook, type Look } from "./lookViews";
import { sizeOfStock } from "./lyingAt";
import { wallAsks, wallDepth, type WallSide, type WallView } from "./walls";
import { FIRST_LIE } from "./lie";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the walls of a bar on the axis, from the core's views", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));

  // A block 20 by 14 by 8 with a hole 5 across and 4 deep in its front face, 14 along it and 4 up. Its front lies on the bar's front,
  // from 25 along the bar and 4 up: the hole's middle is 39 along a bar 70 long and 8 up one 30 high.
  const { mesh, faces } = blockPart(20, 14, 8, { front: [14, 4, 2.5, 4] });
  const model: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [25, 0], lift: 4, size: [20, 14, 8] };
  const found = (JSON.parse(wasm.starterLibrary()) as { tools: Tool[] }).tools.find((t) => t.kind === "drill")!;
  const drill: Tool = { ...found, diameter: 5, tipAngle: 118 };

  async function cut(then: number[]) {
    const turn = (id: string, to: number): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", to } });
    let project: Project = {
      ...read,
      base: { ...read.base, thickness: 30, held: "axis", bar: "rectangular", inChuck: 0 },
      tools: [drill],
      machine: { ...read.machine, holderDiameter: 3, holderHeight: 10, spindleDiameter: 3, axis: { axisBelowTop: 90, backY: -20, jaws: "none", jawsFace: 44, chuckDiameter: 1, tailstockDiameter: 1, clearance: 0.1 } },
      steps: [turn("t", 270)],
      design: { ...read.design!, width: 70, height: 44, scale: 1, mirror: false, regions: [], layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "block", locked: true, model: 1 }], models: [model] },
    };
    const keeper = createUndersideKeeper(async (m, now, face) => JSON.parse(wasm.modelFeaturesOfFace(mesh, JSON.stringify(m), JSON.stringify(faces), JSON.stringify(now), face)).shapes);
    await Promise.all(keeper(project, (update) => void (project = update(project))));
    const hole = shapesOfFace(project.design!, 1, "front").find((r) => r.feature!.hole?.diameter === 5)!;
    const drilling: Step = { id: "d", name: "Drill", material: "hardwood", regionIds: [hole.id], task: { type: "drill", depth: null, toolId: drill.id, fromModel: {} } as Step["task"] };
    project = { ...project, steps: [turn("t", 270), drilling, ...then.map((to, i) => turn(`u${i}`, to))] };
    const text = JSON.stringify(project);
    wasm.modelMap(mesh, JSON.stringify(model), text);
    const timeline = wasm.stockTimeline(text);
    const result = JSON.parse(timeline.info) as StockTimeline;
    expect(result.steps.find((s) => s.stepId === "d")!.errors).toEqual([]);
    const call = async (name: string, _project: Project, a: number, b: Look) => {
      if (name === "seenFrom") {
        const seen = timeline.seenFrom(a, b as string);
        return seen ? { seen: JSON.parse(seen), heights: timeline.seenFromHeights(a, b as string) } : null;
      }
      if (name === "anglePage") return JSON.parse(wasm.anglePage(text, a));
      const seen = wasm.seenAtAngle(text, a, b as number);
      return seen ? { seen: JSON.parse(seen.info), heights: seen.heights } : null;
    };
    const at = result.steps.length;
    const lie = then.length === 0 ? null : lieOf(result.steps[at - 1].side!.rotation) ?? FIRST_LIE;
    const views: Partial<Record<WallSide, WallView>> = {};
    for (const ask of wallAsks(result.steps, at, project, lie)) {
      const seen = await askLook(call as never, project, at, ask.look);
      if (seen) views[ask.side] = seen;
    }
    const lying = { lie: lie!, size: sizeOfStock(project.design!, 30) };
    const depth = (side: WallSide, x: number, z: number) => (views[side] ? wallDepth(views[side], lying, side, [x - 0.2, x + 0.2], [z - 0.2, z + 0.2]) : 0);
    return { views, depth };
  }

  // The bar laid as it first was: the hole is on the front wall. Turned over: it is on the back wall, and as far down from the top.
  it.each([
    ["a list of quarter angles, as it first lay", [0], "front", 8],
    ["a list of quarter angles, turned over", [180], "back", 22],
    ["a list with a slant, as it first lay", [30, 0], "front", 8],
    ["a list with a slant, turned over", [30, 180], "back", 22],
  ] as const)("puts the hole where it is, %s", async (_what, then, wall, up) => {
    const { depth } = await cut([...then]);
    expect(depth(wall, 39, up)).toBeGreaterThan(3);
    // Not mirrored along the bar, not upside down, and not on the other wall.
    expect(depth(wall, 31, up)).toBe(0);
    expect(depth(wall, 39, 30 - up)).toBe(0);
    expect(depth(wall === "front" ? "back" : "front", 39, up)).toBe(0);
    expect(depth(wall === "front" ? "back" : "front", 39, 30 - up)).toBe(0);
  });
});
