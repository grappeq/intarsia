// The page's sums for a bar at a slant against the core's own, where the page's copy of the core is built (`npm run wasm`): the size
// and the rotation of a side, and where the outline of a part and its bottom lie on the page of the angle.

import { describe, expect, it } from "vitest";
import { createAngleCalls } from "../core/angleCalls";
import type { PlacedModel, Project, Step, StepSide } from "../core/types";
import { sidesQuestion } from "../state/sidesAsked";
import { blockPart } from "./edgeMesh";
import type { PartFace } from "./reader";
import { partName } from "./scaledPart";
import { angleKey, partsAtAngle, sizeAtAngle } from "./slantLying";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the sums for a bar at a slant against the core's", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  const { mesh, faces } = blockPart(20, 14, 18, {});

  for (const bar of ["rectangular", "round"] as const) {
    for (const angle of [30, 45, 60, 300]) {
      it(`a ${bar} bar at ${angle}`, () => {
        const round = bar === "round";
        const [deep, thick] = round ? [40, 40] : [44, 30];
        // Off the bar's axis both ways, so that a turn the wrong way round would show.
        const placed: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [20, deep / 2 - 4], lift: thick / 2 - 11, size: [20, 14, 18] };
        const turn: Step = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: angle } };
        const facing: Step = { id: "f", name: "Facing 1", material: "hardwood", regionIds: [], task: { type: "facing", above: 0, depth: 0.5, margin: 0, pattern: "raster", toolId: null } };
        const project: Project = {
          ...read,
          base: { ...read.base, thickness: thick, held: "axis", bar },
          steps: [turn, facing],
          design: { ...read.design!, width: 70, height: deep, scale: 1, mirror: false, regions: [], layers: undefined, models: [placed] },
        };
        const first = [70, deep, thick] as const;
        const sides: StepSide[] = JSON.parse(wasm.stepSides(JSON.stringify(sidesQuestion(project))));
        const seen = sizeAtAngle(angle, first, round);
        for (let i = 0; i < 3; i++) expect(seen[i]).toBeCloseTo(sides[1].size![i], 6);
        const rows = sides[1].rotation.flat();
        angleKey(angle).split(",").forEach((v, i) => expect(Number(v)).toBeCloseTo(rows[i], 9));

        const calls = createAngleCalls(wasm, () => null, () => ({ part: { triangles: mesh, faces: faces as unknown as PartFace[] }, setAside: false }));
        const found = calls.modelFeaturesOfAngle(partName(placed), placed, null, project, angle);
        const outline = found.shapes.find((shape) => shape.feature.kind === "outline")!;
        const [there] = partsAtAngle([{ id: 1, triangles: mesh, at: [placed.at[0], placed.at[1], placed.lift!] }], angle, first, seen);
        const of = (k: number) => Array.from({ length: there.triangles.length / 3 }, (_, i) => there.triangles[i * 3 + k]);
        for (const k of [0, 1]) {
          const ring = outline.outer.map((p) => p[k]);
          expect(Math.min(...ring)).toBeCloseTo(Math.min(...of(k)), 2);
          expect(Math.max(...ring)).toBeCloseTo(Math.max(...of(k)), 2);
        }
        expect(outline.feature.floor).toBeCloseTo(Math.min(...of(2)), 2);
      });
    }
  }
});
