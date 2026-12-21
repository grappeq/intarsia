// What a tied step records as the stock's thickness, against the core's own build, where the page's copy of the core is built
// (`npm run wasm`): the thickness as the material lies at the step, which is what the core compares when it builds the step.

import { describe, expect, it, vi } from "vitest";

// The page's core client, answered by the built core itself.
const held = vi.hoisted(() => ({ wasm: null as null | Record<string, (...args: string[]) => string> }));
vi.mock("../core/client", () => ({
  core: {
    call: async (name: string, project: unknown, ...rest: string[]) => {
      const answer = held.wasm![name](JSON.stringify(project), ...rest);
      return answer === undefined || answer === null ? null : JSON.parse(answer);
    },
  },
}));

import type { Built, Tool, PlacedModel, Project, Step, TurnStep } from "../core/types";
import { blockPart, type Pockets } from "./edgeMesh";
import { shapesOfFace } from "./features";
import { createUndersideKeeper } from "./undersides";
import { tieOf } from "./tie";
import { withBuilt } from "./built";
import { lieSaid, stockSizeOf } from "../agent/turn";
import { recordBuilt, type RecordAction } from "../state/work";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the stock a tied step records, against the core's own build", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  held.wasm = wasm as unknown as Record<string, (...args: string[]) => string>;
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));

  // A block with a hole 5 across in its front face, in a stock 110 by 70 by 10.
  const pockets: Pockets = { front: [14, 4, 2.5, 5], bottom: [10, 7, 2.5, 5] };
  const { mesh, faces } = blockPart(20, 14, 8, pockets);
  const facesJson = JSON.stringify(faces);
  const model: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [10, 10], size: [20, 14, 8] };
  const turn: Step = { id: "t", name: "t", material: "hardwood", regionIds: [], task: { type: "turn", about: "x", angle: 270 } as TurnStep };
  const base = (width: number, height: number, steps: Step[] = []): Project => ({
    ...read,
    base: { ...read.base, thickness: 10 },
    steps,
    design: { ...read.design!, width, height, scale: 1, mirror: false, regions: [], layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "block", locked: true, model: 1 }], models: [model] },
  });

  /** The project: the material stood on its back edge, a drilling tied to the front edge's hole after the turn. */
  async function turnedWithDrilling(depth: number, turning: Step = turn, face: "front" | "bottom" = "front"): Promise<Project> {
    const turned = base(110, depth, [turning]);
    const keeper = createUndersideKeeper(async (m, now, face) => JSON.parse(wasm.modelFeaturesOfFace(mesh, JSON.stringify(m), facesJson, JSON.stringify(now), face)).shapes);
    let current = turned;
    await Promise.all(keeper(turned, (update) => void (current = update(current))));
    const hole = shapesOfFace(current.design!, 1, face).find((r) => r.feature!.hole?.diameter === 5)!;
    const drill = (JSON.parse(wasm.starterLibrary()) as { tools: Tool[] }).tools.find((t) => t.kind === "drill") ?? read.tools[0];
    const drilling: Step = { id: "d", name: "Drill", material: "hardwood", regionIds: [hole.id], task: { type: "drill", depth: null, toolId: drill.id, fromModel: {} } as Step["task"] };
    return { ...current, tools: [...current.tools.filter((t) => t.id !== drill.id), drill], steps: [turning, drilling] };
  }
  const notesOf = (project: Project): string[] => (JSON.parse(wasm.exportSteps(JSON.stringify(project), JSON.stringify(["d"]))) as Built).notes ?? [];
  const since = (notes: string[]) => notes.filter((n) => n.includes("Since it was last generated"));

  /** What the page records for the drilling in `project`, written into the project. */
  async function recorded(project: Project): Promise<Project> {
    let written = project;
    await recordBuilt(project, ["d"], (action: RecordAction) => {
      written = withBuilt(written, action.built, action.stock, action.builtLevels);
    }, 1);
    return written;
  }

  it("is the thickness as the material lies at the step: no note of a changed stock, and one when the stock's depth changes", async () => {
    const project = await turnedWithDrilling(70);
    expect(project.steps[1].regionIds.length).toBe(1);
    const written = await recorded(project);
    const tie = tieOf(written.steps[1])!;
    expect(tie.built).toBeDefined();
    // Stood on its back edge, the 70 deep stock is 70 thick.
    expect(tie.builtStock).toBe(70);
    expect(since(notesOf(written))).toEqual([]);
    // The stock made deeper afterwards is told.
    const deeper: Project = { ...written, design: { ...written.design!, height: 80 } };
    expect(since(notesOf(deeper)).join(" ")).toMatch(/stock is 80 mm thick, was 70/);
  });

  it("stays the first lie's thickness where the turn leaves the face underneath up", async () => {
    const over: Step = { ...turn, task: { type: "turn", about: "y", angle: 180 } as TurnStep };
    const written = await recorded(await turnedWithDrilling(70, over, "bottom"));
    expect(tieOf(written.steps[1])?.builtStock).toBe(10);
    expect(since(notesOf(written))).toEqual([]);
  });

  it("counts the drawing's scale in the stock's size: 35 deep, scaled by 2, is 70 thick on its back edge", async () => {
    const project = await turnedWithDrilling(70);
    const scaled: Project = { ...project, design: { ...project.design!, height: 35, scale: 2 } };
    // The core's own size of the material as it lies, with the drawing in the project.
    const sides = JSON.parse(wasm.stepSides(JSON.stringify(scaled))) as { stepId: string; size: [number, number, number] }[];
    expect(sides.find((s) => s.stepId === "d")!.size[2]).toBe(70);
    const written = await recorded(scaled);
    expect(tieOf(written.steps[1])!.builtStock).toBe(70);
    // The size an agent is told is the core's too.
    const said = lieSaid(sides[1] as never, stockSizeOf(scaled));
    expect(said.size).toEqual({ width: sides[1].size[0], depth: sides[1].size[1], thickness: 70 });
  });
});
