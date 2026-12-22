// What a drill's point left, against the core's own places, where the page's copy of the core is built (`npm run wasm`): the places of
// a side with an edge up are on that edge's page, where the part's shapes of the edge are kept, however the edge came up.

import { describe, expect, it } from "vitest";
import type { PartChecked, PlacedModel, Project, Step, StockTimeline, Tool, TurnStep } from "../core/types";
import { blockPart, type Pockets } from "./edgeMesh";
import { shapesOfFace } from "./features";
import { drilledHoles, splitLeft } from "./sideLeft";
import { createUndersideKeeper } from "./undersides";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("what a drill's point left, against the core's own places", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));

  // A block with a flat-floored hole 5 across and 4 deep in its front face, off the middle so that a mirrored or spun frame misses it.
  const pockets: Pockets = { front: [14, 4, 2.5, 4] };
  const { mesh, faces } = blockPart(20, 14, 8, pockets);
  const model: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [10, 10], size: [20, 14, 8] };
  const tool = (JSON.parse(wasm.starterLibrary()) as { tools: Tool[] }).tools.find((t) => t.kind === "drill")!;
  const drillOf5: Tool = { ...tool, diameter: 5, tipAngle: 118 };

  async function places(turning: TurnStep) {
    const turn: Step = { id: "t", name: "t", material: "hardwood", regionIds: [], task: turning };
    let project: Project = {
      ...read,
      base: { ...read.base, thickness: 10 },
      steps: [turn],
      design: { ...read.design!, width: 110, height: 40, scale: 1, mirror: false, regions: [], layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "block", locked: true, model: 1 }], models: [model] },
    };
    const keeper = createUndersideKeeper(async (m, now, face) => JSON.parse(wasm.modelFeaturesOfFace(mesh, JSON.stringify(m), JSON.stringify(faces), JSON.stringify(now), face)).shapes);
    await Promise.all(keeper(project, (update) => void (project = update(project))));
    const hole = shapesOfFace(project.design!, 1, "front").find((r) => r.feature!.hole?.diameter === 5)!;
    const drilling: Step = { id: "d", name: "Drill", material: "hardwood", regionIds: [hole.id], task: { type: "drill", depth: null, toolId: drillOf5.id, fromModel: {} } as Step["task"] };
    project = { ...project, tools: [drillOf5], steps: [turn, drilling] };
    const text = JSON.stringify(project);
    wasm.modelMap(mesh, JSON.stringify(model), text);
    const timeline = wasm.stockTimeline(text);
    const result = JSON.parse(timeline.info) as StockTimeline;
    timeline.free();
    return { project, result, part: result.models![0] as PartChecked };
  }

  it.each([
    ["the front edge up", { type: "turn", about: "x", angle: 270 }],
    ["the front edge up and spun on the bed", { type: "turn", moves: [{ about: "x", angle: 270 }, { about: "z", angle: 180 }] }],
  ] as const)("finds the point's material in the hole with %s", async (_what, turning) => {
    const { project, result, part } = await places(turning as unknown as TurnStep);
    const side = part.sides!.find((s) => s.face === "front")!;
    expect(result.steps.find((s) => s.stepId === "d")!.errors).toEqual([]);
    expect(side.places!.count).toBe(side.places!.largest.length);
    const drilled = drilledHoles(project, 1, "front", () => true);
    expect(drilled).toHaveLength(1);
    const { drill } = splitLeft(side, drilled);
    expect(drill, JSON.stringify(side.places)).not.toBeNull();
    expect(drill!.most).toBeGreaterThan(0.5);
    expect(drill!.most).toBeLessThanOrEqual(drilled[0].point + 0.05);
  });
});
