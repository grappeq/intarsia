// What no side reaches of a part on the 4th axis, as the page asks the core: from the stock as it was worked out to the core's answer,
// with what a lathe profile turns counted only where the profile counts as cut. Needs the page's copy of the core (`npm run wasm`).

import { describe, expect, it } from "vitest";
import type { PlacedModel, Project, Step, StockTimeline, Unreached } from "../core/types";
import { asTurned } from "./turnedParts";
import { projectForReach } from "./undersides";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

/** The side of a cylinder 40 long and 10 across along X, in 48, as nine numbers a triangle. */
const cylinder = (() => {
  const at = (x: number, i: number) => [x, 5 * Math.cos((i * Math.PI) / 24), 5 * Math.sin((i * Math.PI) / 24)];
  return new Float32Array(Array.from({ length: 48 }, (_, i) => [at(0, i), at(40, i), at(40, i + 1), at(0, i), at(40, i + 1), at(0, i + 1)].flat()).flat());
})();

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("what no side reaches of a turned part", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  const model = { id: 1, fingerprint: "0".repeat(64), name: "peg", up: "+z", at: [10, 2], size: [40, 10, 10], lift: 2 } as PlacedModel;
  const step = (id: string, task: object) => ({ id, name: id, material: "hardwood", regionIds: [], task }) as unknown as Step;
  const project: Project = {
    ...read,
    base: { ...read.base, held: "axis", thickness: 14 },
    design: { ...read.design!, width: 60, height: 14, regions: [], models: [model] },
    steps: [step("l", { type: "lathe", model: 1, clearingToolIds: [], allowance: 0.2, ridge: 0.02, neck: 2 }), step("t", { type: "turn", to: 90 })],
  };
  const area = (countsAsCut: boolean | null) => {
    const timeline = countsAsCut === null ? null : { project, result: { steps: [{ stepId: "l", countsAsCut }] } as unknown as StockTimeline };
    const asked = projectForReach(asTurned(timeline, project));
    return (JSON.parse(wasm.modelUnreached(cylinder, null, JSON.stringify(asked), 1)) as Unreached).area;
  };

  it("is nothing once its profile has cut, and the side away from every face up before that and where it did not", () => {
    expect(area(true)).toBe(0);
    expect(area(null)).toBeGreaterThan(100);
    expect(area(false)).toBe(area(null));
  });
});
