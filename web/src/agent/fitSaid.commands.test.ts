// `step_build`'s `fit` beside the list's glue-up, run against the app's own reducer with a core that gives a made-up fit and list.

import { describe, expect, it, vi } from "vitest";

const BUILT = { fileName: "p.nc", gcode: "", stock: { width: 200, height: 150, thickness: 18 }, stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, perTool: [] }, before: [], warnings: [], notes: [], narrow: [] };
const FIT = { verdict: { seat: "seated", gaps: "none", atDepth: true, clear: true, good: true }, report: { proud: 0 }, problems: [] };

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string) => Promise.resolve(method === "checkFit" ? FIT : { built: BUILT, problems: [], checks: [] }),
    cancel: () => undefined,
    call: (method: string) => (method === "modelMapsLacking" || method === "buildPartsLacking" ? Promise.resolve([]) : Promise.reject(new Error("no core in a test"))),
  },
}));

import type { Design, Project, StockTimeline, Tool } from "../core/types";
import { newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const mill = { id: "m", name: "Ø3", kind: "flat_end", diameter: 3, shankDiameter: 3, flutes: 2, cutting: [row] } as unknown as Tool;
const vbit = { id: "b", name: "V60", kind: "v_bit", diameter: 6, tipAngle: 60, tipDiameter: 0.1, shankDiameter: 6, flutes: 2, cutting: [row] } as unknown as Tool;
const made = newStep("vcarve", [1], [], initial.project.setup);
const step = { ...made, id: "v", name: "v", task: { ...made.task, clearingToolIds: ["m"], vbitToolId: "b" } };
const glue = { ...newStep("glue" as never, [], [], initial.project.setup), id: "g", task: { type: "glue", inlayId: "v" } };
const design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 1, layer: 0, outer: [[0, 0], [20, 0], [20, 20], [0, 20]], holes: [] }], layers: [{ id: 0, name: "Layer 1" }] } as unknown as Design;
const project = { ...initial.project, design, steps: [step, glue] } as unknown as Project;

const listOf = (proud: number) => ({ steps: [{ stepId: "g", problems: [], errors: [], warnings: [], seat: { height: 0, above: 7, proud } }], parts: [] }) as unknown as StockTimeline;

async function fitOf(timeline: AppState["timeline"]) {
  let state: AppState = { ...initial, ready: true, tools: [mill, vbit], project, timeline };
  const host: Host = { state: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
  return ((await runCommand("step_build", { id: "v" }, host)) as Record<string, any>).fit;
}

describe("step_build's fit and the list's glue-up", () => {
  it("says where the list rests the plug otherwise than designed", async () => {
    const fit = await fitOf({ project, result: listOf(5.54277), errors: [] });
    expect(fit.verdict).toEqual(FIT.verdict);
    expect(fit.stockList).toEqual({ proud: 5.543, note: "Stock, step by step: glued into the stock as the steps before leave it, the plug rests 5.54 mm higher than designed." });
  });

  it("adds nothing where the list agrees or is not known for the project", async () => {
    for (const timeline of [{ project, result: listOf(0), errors: [] }, { project: { ...project }, result: listOf(5), errors: [] }, null]) {
      expect(await fitOf(timeline)).not.toHaveProperty("stockList");
    }
  });
});
