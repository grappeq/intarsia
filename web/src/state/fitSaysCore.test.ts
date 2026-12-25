// The real core on two V-carve inlays 14 mm apart, the first glued in and left standing with its backer: the second's fit, of its
// parts cut alone, seats as designed, and the list's glue-up of it rests on the first's backer. Run where the page's copy of the core
// is built (`npm run wasm`).

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { Project, Step, StockTimeline, Tool } from "../core/types";
import { fitInList } from "./fitSays";
import { newStep } from "./model";
import { initial } from "./store";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const mill = { id: "m", name: "Ø2", kind: "flat_end", diameter: 2, shankDiameter: 2, fluteLength: 20, flutes: 2, cutting: [row] } as unknown as Tool;
const vbit = { id: "v", name: "V60", kind: "v_bit", diameter: 6, tipAngle: 60, tipDiameter: 0.1, shankDiameter: 6, fluteLength: 20, flutes: 2, cutting: [row] } as unknown as Tool;
const region = (id: number, x0: number) => ({ id, layer: 0, outer: [[x0, 20], [x0 + 20, 20], [x0 + 20, 40], [x0, 40]], holes: [] });
const inlay = (id: number) => {
  const made = newStep("vcarve", [id], [], initial.project.setup);
  return { ...made, id: `i${id}`, name: `Inlay ${id}`, task: { ...made.task, clearingToolIds: ["m"], vbitToolId: "v" } } as Step;
};
const glue = (id: string) => ({ ...newStep("glue" as never, [], [], initial.project.setup), id: `g${id}`, task: { type: "glue", inlayId: id } }) as unknown as Step;
const project = {
  ...initial.project,
  design: { sourceName: "", width: 120, height: 60, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [region(1, 20), region(2, 54)] },
  base: { ...initial.project.base, thickness: 18 },
  tools: [mill, vbit],
  steps: [inlay(1), glue("i1"), inlay(2), glue("i2")],
} as unknown as Project;

describe.skipIf(!existsSync(wasmFile))("a fit beside the list's glue-up of its plug", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  it("seats as designed cut alone, and rests high on the backer of the inlay glued in before it", () => {
    const fit = JSON.parse(wasm.checkFit(JSON.stringify(project), "i2").info);
    expect(fit.verdict).toMatchObject({ seat: "seated", atDepth: true, good: true, gaps: "none" });
    const result: StockTimeline = JSON.parse(wasm.stockTimeline(JSON.stringify(project)).info);
    const list = { project, result };
    expect(fitInList(list, project, "i2")?.proud).toBeCloseTo(5.54, 1);
    // The first inlay, with nothing in its way, rests as designed.
    expect(fitInList(list, project, "i1")).toBeNull();
  });
});
