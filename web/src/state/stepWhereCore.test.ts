// The thickness where a step is cut, and how the material lies there, against the core's own sides, where the page's copy of the
// core is built (`npm run wasm`).

import { describe, expect, it } from "vitest";
import type { Project, Step, StepSide, TurnStep } from "../core/types";
import { stepWhereBy } from "./stepWhere";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("where a step is cut, against the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));

  const step = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "facing", above: 0, depth: 1, margin: 0, pattern: "raster", toolId: null } }) as unknown as Step;
  const turn = (id: string, task: Partial<TurnStep>): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", ...task } as TurnStep });
  // A stock 110 by 70 and 10 thick, so that each way it can lie gives a thickness of its own: 10, 70 and 110.
  const project = (steps: Step[]): Project => ({ ...read, base: { ...read.base, thickness: 10 }, steps, design: { ...read.design!, width: 110, height: 70, scale: 1, mirror: false, layers: undefined, models: [], regions: [] } as Project["design"] });
  const turns: [string, Partial<TurnStep>][] = [
    ["none", {}],
    ["spun", { about: "z", angle: 90 }],
    ["over", { about: "x", angle: 180 }],
    ["front edge", { about: "x", angle: 90 }],
    ["back edge", { about: "x", angle: 270 }],
    ["left edge", { about: "y", angle: 90 }],
    ["right edge", { about: "y", angle: 270 }],
  ];

  for (const [name, task] of turns) {
    it(`is the thickness the core says for the material lying ${name}`, () => {
      const p = project(name === "none" ? [step("s")] : [turn("t", task), step("s")]);
      // With the drawing, so that the core's size is as the material lies, whole.
      const sides: StepSide[] = JSON.parse(wasm.stepSides(JSON.stringify(p)));
      const own = sides.find((s) => s.stepId === "s");
      if (!own) throw new Error("no side");
      const where = stepWhereBy(sides, "s", p);
      expect(where.thickness).toBe(own.size?.[2]);
    });
  }
});
