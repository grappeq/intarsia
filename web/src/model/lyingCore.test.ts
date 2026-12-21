// The material lying as a turn over about X, about Y and two turns leaves it, against the core's own rotation (`stepSides`, where the
// page's copy of the core is built: `npm run wasm`): a point of the part lies where that rotation, about the middle of the material,
// takes it, and what the page draws of it is the same. Held for a turn about X as for one about Y, which the tests beside have.

import { describe, expect, it } from "vitest";
import type { Project, Step, StepSide } from "../core/types";
import { lieOf, pointLying, shownLying, tagLying, type Size } from "./lying";
import { lieAt, partsAtStep } from "./lyingAt";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v23-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the lie of a turn over against the core's own rotation", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  const turnAbout = (id: string, about: "x" | "y"): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", about, angle: 180 } });
  const sidesOf = (abouts: ("x" | "y")[]): StepSide[] => {
    const steps = abouts.map((about, i) => turnAbout(`t${i}`, about));
    const project: Project = { ...read, steps, design: { ...read.design!, width: 70, height: 50, scale: 1, mirror: false } };
    return JSON.parse(wasm.stepSides(JSON.stringify({ ...project, design: null })));
  };
  const size: Size = [70, 50, 12];
  /** Where the rotation takes a point of the first lie, about the middle of the material: the lie the core says. */
  const rotated = (rotation: number[][], p: number[]): number[] => {
    const c = size.map((n) => n / 2);
    return [0, 1, 2].map((i) => c[i] + [0, 1, 2].reduce((sum, j) => sum + rotation[i][j] * (p[j] - c[j]), 0) + 0);
  };
  const points = [[10, 20, 3], [0, 0, 0], [70, 50, 12], [33.5, 4.25, 11]];

  const diag = (f: readonly number[]) => [[f[0], 0, 0], [0, f[1], 0], [0, 0, f[2]]];
  it("is a flip of the axes the core's rotation says, for a turn about X, about Y and for two turns", () => {
    for (const [what, abouts, flips] of [
      ["about X", ["x"], [1, -1, -1]],
      ["about Y", ["y"], [-1, 1, -1]],
      ["X then Y", ["x", "y"], [-1, -1, 1]],
    ] as const) {
      const last = sidesOf([...abouts]).at(-1)!;
      expect(lieOf(last.rotation), what).toEqual(diag(flips));
      for (const p of points) expect(pointLying(lieOf(last.rotation)!, size, p as [number, number, number]), `${what} ${p}`).toEqual(rotated(last.rotation, p));
    }
  });

  it("draws a part, and a number tag, where the core's rotation takes them, for a turn about X", () => {
    const sides = sidesOf(["x"]);
    const last = sides.at(-1)!;
    const part = { id: 1, triangles: Float32Array.from([0, 0, 0, 10, 0, 0, 0, 5, 2]), at: [10, 20, 1] as [number, number, number] };
    const [turned] = shownLying([part], lieOf(last.rotation), size);
    const [a, b, c] = [[10, 20, 1], [20, 20, 1], [10, 25, 3]];
    expect([...turned.triangles]).toEqual([...rotated(last.rotation, a), ...rotated(last.rotation, b), ...rotated(last.rotation, c)]);
    expect(partsAtStep([part], sides, last.stepId, size)[0].triangles).toEqual(turned.triangles);
    expect(lieAt(sides, last.stepId)).toBe(JSON.stringify([[1, 0, 0], [0, -1, 0], [0, 0, -1]]));
    const tag = tagLying({ x: 10, y: 20, z: 1 } as never, "bottom", lieOf(last.rotation), size);
    expect([tag.x, tag.y]).toEqual(rotated(last.rotation, [10, 20, 0]).slice(0, 2));
  });
});
