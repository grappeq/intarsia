// The calls for a bar on the 4th axis at any angle, against the core, where the page's copy of it is built (`npm run wasm`).

import { describe, expect, it } from "vitest";
import { blockPart } from "../model/edgeMesh";
import { angleOfKey, shapesAtAngle } from "../model/shapeFaces";
import { saidOfStep } from "../model/slant";
import { sidesAskedKey, sidesQuestion } from "../state/sidesAsked";
import { createAngleCalls } from "./angleCalls";
import type { PartFace } from "../model/reader";
import type { PlacedModel, Project, Step, StepSide } from "./types";
import { partName } from "../model/scaledPart";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the calls for a bar at any angle", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));

  const { mesh, faces } = blockPart(20, 14, 18, { back: [8, 3, 13, 8, 5] });
  const placed: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [20, 15], lift: 6, size: [20, 14, 18] };
  const turn: Step = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: 30 } };
  const facing: Step = { id: "f", name: "Facing 1", material: "hardwood", regionIds: [], task: { type: "facing", above: 0, depth: 0.5, margin: 0, pattern: "raster", toolId: null } };
  const bar = (steps: Step[], width = 70): Project => ({
    ...read,
    base: { ...read.base, thickness: 30, held: "axis" },
    steps,
    design: { ...read.design!, width, height: 44, scale: 1, mirror: false, regions: [], layers: undefined, models: [placed] },
  });
  let held: string | null = null;
  const calls = createAngleCalls(wasm, () => held, () => ({ part: { triangles: mesh, faces: faces as unknown as PartFace[] }, setAside: false }));
  const c = Math.sqrt(3) / 2;

  it("says the page of an angle", () => {
    const page = calls.anglePage(bar([]), 390);
    expect(page.angle).toBe(30);
    expect(page.width).toBeCloseTo(70);
    expect(page.depth).toBeCloseTo(44 * c + 15);
    expect(page.thickness).toBeCloseTo(22 + 30 * c);
    expect(page.rotation[2][1]).toBeCloseTo(0.5);
  });

  it("says the angle that brings a direction up, or why none does", () => {
    expect(calls.angleBringingUp(0, [0, 0.5, c])).toEqual({ angle: 30, there: false });
    const leans = calls.angleBringingUp(0, [1, 0, -1]);
    expect(leans).toMatchObject({ nearest: 180, degreesOff: 45 });
  });

  it("finds a part's shapes of an angle, their keys saying it", () => {
    const found = calls.modelFeaturesOfAngle(partName(placed), placed, null, bar([]), 30);
    expect(found.shapes.length).toBeGreaterThan(0);
    expect(found.shapes.every((shape) => angleOfKey(shape.feature.key) === 30)).toBe(true);
    expect(shapesAtAngle(found.shapes, 30)).toHaveLength(found.shapes.length);
    expect(shapesAtAngle(found.shapes, 90)).toHaveLength(0);
  });

  it("gives the stock at an angle only of the timeline held for this project", () => {
    const project = bar([turn]);
    held = null;
    expect(calls.seenAtAngle(project, 1, 30)).toBeNull();
    wasm.stockTimeline(JSON.stringify(project)).free();
    held = JSON.stringify(project);
    expect(calls.seenAtAngle(bar([turn], 71), 1, 30)).toBeNull();
    const seen = calls.seenAtAngle(project, 1, 30)!;
    expect(seen.seen).toMatchObject({ angle: 30, from: "above" });
    expect(seen.heights).toHaveLength(seen.seen.nx * seen.seen.ny);
    expect(seen.seen.rotation).toHaveLength(3);
    expect(seen.seen.rotation[2][1]).toBeCloseTo(0.5);
  });

  it("has the size of a step at a slant from the core, asked with the drawing and anew when the bar changes", () => {
    const project = bar([turn, facing]);
    const sides: StepSide[] = JSON.parse(wasm.stepSides(JSON.stringify(sidesQuestion(project))));
    const said = saidOfStep(sides[1]);
    expect(said).toMatchObject({ angle: 30, slant: true });
    expect(said.size![0]).toBeCloseTo(70);
    expect(said.size![1]).toBeCloseTo(44 * c + 15);
    expect(said.size![2]).toBeCloseTo(22 + 30 * c);
    expect(sidesAskedKey(bar([turn, facing], 71))).not.toBe(sidesAskedKey(project));
  });
});
