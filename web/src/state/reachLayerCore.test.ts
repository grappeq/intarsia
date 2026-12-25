// The layer and the line over the core's own answer for a bar in a chuck. The sizes are made up.

import { describe, expect, it } from "vitest";
import type { Project, Tool } from "../core/types";
import { DEFAULT_MACHINE, newProject } from "./model";
import { reachAsk } from "./reachBit";
import { reachLayer, reachLine } from "./reachLayer";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);
const wasm = built ? await import("../wasm/inlay_wasm") : null;
wasm?.initSync({ module: readFileSync(wasmFile) });

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const mill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, length: 40, cutting: [row] } as unknown as Tool;

/** A round bar 40 across and 160 long, 15 of it in a chuck that sweeps 70. */
const project: Project = {
  ...newProject("Bar"),
  design: { sourceName: "", width: 160, height: 40, scale: 1, mirror: false, regions: [] },
  base: { thickness: 40, material: "hardwood", held: "axis", bar: "round", inChuck: 15 },
  machine: { ...DEFAULT_MACHINE, holderDiameter: 20, holderHeight: 6, spindleDiameter: undefined, spindleLeft: 30, spindleRight: 40, minGrip: 10, axis: { jaws: "none", jawsFace: 44, chuckDiameter: 70, tailstockDiameter: 70, axisBelowTop: 120, backY: -20 } },
  tools: [mill],
};

const asked = (tool: Tool) => JSON.parse(wasm!.reachOnBar(JSON.stringify(project), JSON.stringify(reachAsk(project, tool, -1))));

describe.skipIf(!built)("the reach over the core's answer", () => {
  it("draws the tips as no cut and the rest to its depth, and says it", () => {
    const got = asked({ ...mill, fluteLength: 9.5 });
    const layer = reachLayer(got, { originX: 0, kx: 1, axisY: 0, ky: 1, font: 4 });
    expect(layer.rects.map((r) => [r.kind, r.x, r.height])).toEqual([
      ["nocut", 15, 40],
      ["reach", 27, 9.5],
    ]);
    expect(reachLine(got, false)!.line).toBe("Sticking out 30, it cuts 9.5 past the jaws, no cut beside them. Its cutting edges are 9.5 long. To reach the axis everywhere it must be out 31, and no file lets it out more than 30.");
  });

  it("says where no file lets the bit out as far as the axis asks, and that the edges are not known", () => {
    expect(reachLine(asked(mill), false)!.line).toBe(
      "Sticking out 30, it has room for 20 in the middle, 19 toward the jaws, no cut beside them. How long its cutting edges are is not known, so nor is how deep it cuts. To reach the axis everywhere it must be out 31, and no file lets it out more than 30.",
    );
  });
});
