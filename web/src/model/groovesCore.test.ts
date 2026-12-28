// A grooved bar made here: its list from the real core, a step of all the grooves of one kind built into a file. Needs the page's
// copy of the core (`npm run wasm`).

import { describe, expect, it, vi } from "vitest";

// The store is loaded for a new project alone: its client of the core starts no worker here.
vi.mock("../core/client", () => ({ core: { call: async () => [] } }));
import type { GrooveList, PlacedModel, Project, Step, Tool } from "../core/types";
import { DEFAULT_MACHINE, newProject } from "../state/model";
import { grooveLines, withAllGrooves } from "./grooves";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

const [LONG, ACROSS] = [20, 12];

/** A bar 10 across and 20 long with three straight grooves 1 mm deep, 120° apart. */
function grooved(): Float32Array {
  const ring = Array.from({ length: 72 }, (_, k) => {
    const [r, a] = [k % 24 <= 4 ? 4 : 5, (k * 5 * Math.PI) / 180];
    return [r * Math.cos(a), r * Math.sin(a)];
  });
  return new Float32Array(
    ring.flatMap(([y, z], k) => {
      const [v, w] = ring[(k + 1) % ring.length];
      return [
        0, y, z, LONG, v, w, LONG, y, z, 0, y, z, 0, v, w, LONG, v, w,
        0, 0, 0, 0, v, w, 0, y, z, LONG, 0, 0, LONG, y, z, LONG, v, w,
      ];
    }),
  );
}

const row = { material: "hardwood", rpm: 10000, feed: 600, plunge: 200, stepover: 0.4, stepdown: 1 };
const MILL = { id: "m", name: "1 mm ball", kind: "ball_end", diameter: 1, shankDiameter: 3, flutes: 2, fluteLength: 6, cutting: [row] } as unknown as Tool;

describe.skipIf(!existsSync(wasmFile))("grooves of a part, through the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const triangles = grooved();
  const size = [0, 1, 2].map((k) => {
    const of = triangles.filter((_, i) => i % 3 === k);
    return Math.max(...of) - Math.min(...of);
  }) as [number, number, number];
  const model = { id: 1, fingerprint: "a".repeat(64), name: "peg.stl", up: "+z", turn: 0, at: [14, ACROSS / 2 - size[1] / 2], lift: ACROSS / 2 - size[2] / 2, size } as PlacedModel;
  const project = (steps: Step[]): Project => ({
    ...newProject("Peg"),
    base: { thickness: ACROSS, material: "hardwood", held: "axis", bar: "round" },
    machine: DEFAULT_MACHINE,
    tools: [MILL],
    design: { sourceName: "", width: 60, height: ACROSS, scale: 1, mirror: false, regions: [], models: [model] },
    steps,
  });

  it("are listed, picked all at once and cut into a file with no error", () => {
    const list: GrooveList = JSON.parse(wasm.modelGrooves(triangles, JSON.stringify(project([])), 1));
    expect(list.cannot).toEqual([]);
    expect(list.of).toHaveLength(triangles.length / 9);
    expect(list.grooves.map((g) => g.alike)).toEqual([0, 0, 0]);
    const picked = withAllGrooves(list, [list.grooves[1].at]);
    expect(picked).toHaveLength(3);
    const step = { id: "s", name: "s", material: "hardwood", regionIds: [], setup: newProject("x").setup, task: { type: "grooves", model: 1, picked, clearingToolIds: ["m"], ridge: 0.05 } } as Step;
    const made = project([step]);
    for (const id of JSON.parse(wasm.buildPartsLacking(JSON.stringify(made))) as number[]) wasm.buildPartKeep(triangles, JSON.stringify(made.design!.models!.find((m) => m.id === id)));
    const file: string = JSON.parse(wasm.exportSteps(JSON.stringify(made), JSON.stringify(["s"]))).gcode;
    expect(file).toContain("G1");
    expect(file).toMatch(/A-?\d/);
    expect(grooveLines(made, 1, list, null)).toEqual([]);
  });
});
