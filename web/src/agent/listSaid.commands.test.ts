// `step_build` beside the stock, step by step: with it worked out, out of date and never worked out, run against the app's own
// reducer with a core that gives a made-up file and list. The file is clean on its own; the list is not.

import { describe, expect, it, vi } from "vitest";

const BUILT = { fileName: "p.nc", gcode: "", stock: { width: 200, height: 150, thickness: 18 }, stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, perTool: [] }, before: [], warnings: [], notes: [], narrow: [] };
const FREED = "One piece is cut free, about 3 by 2 mm, with its middle at X 1 Y 1 mm on its board: it is loose once cut and can be thrown by the tool.";
const RAPID = { line: 10, message: "A rapid move goes through the stock.", kind: "rapid" };

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string) => (method === "previewPart" ? Promise.resolve({ built: BUILT, problems: [], checks: [] }) : Promise.reject(new Error("no core in a test"))),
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
const made = newStep("pocket", [1], [], initial.project.setup);
const step = { ...made, id: "p", name: "p", task: { ...made.task, clearingToolIds: ["m"] } };
const design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 1, layer: 0, outer: [[0, 0], [20, 0], [20, 20], [0, 20]], holes: [] }], layers: [{ id: 0, name: "Layer 1" }] } as unknown as Design;
const project = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 }, steps: [step] } as Project;

const listOf = (problems: unknown[]) => ({ steps: [{ stepId: "p", suppressed: false, problems, errors: [], warnings: [FREED] }], parts: [] }) as unknown as StockTimeline;

async function build(timeline: AppState["timeline"]) {
  let state: AppState = { ...initial, ready: true, tools: [mill], project, timeline };
  const host: Host = { state: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
  const out = (await runCommand("step_build", { id: "p" }, host)) as Record<string, any>;
  return Object.values(out.parts)[0] as Record<string, any>;
}

describe("step_build and the stock, step by step", () => {
  it("says what the list finds, with its checks, where it is worked out for the project", async () => {
    const part = await build({ project, result: listOf([RAPID]), errors: [] });
    expect(part.problemCount).toBe(0);
    expect(part.stockList).toEqual({ checked: true, problemCount: 1, problems: [{ message: RAPID.message, kind: "rapid" }], errors: [], note: "Stock, step by step finds problems in this step: do not run this file." });
    expect(part.warnings).toEqual([FREED]);
  });

  it("notes errors with no problems, too", async () => {
    const result = listOf([]);
    result.steps[0].errors = ["It cannot be done."];
    const part = await build({ project, result, errors: [] });
    expect(part.stockList.errors).toEqual(["It cannot be done."]);
    expect(part.stockList.note).toContain("do not run");
  });

  it("has no note where the list finds nothing", async () => {
    const part = await build({ project, result: listOf([]), errors: [] });
    expect(part.stockList).toEqual({ checked: true, problemCount: 0, errors: [] });
  });

  it("says it is not checked where the list is of an older project, or not worked out", async () => {
    for (const timeline of [{ project: { ...project }, result: listOf([RAPID]), errors: [] }, null]) {
      const part = await build(timeline);
      expect(part.stockList.checked).toBe(false);
      expect(part.stockList.note).toContain("timeline_build");
      expect(part.warnings).toEqual([]);
    }
  });
});
