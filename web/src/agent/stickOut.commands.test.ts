// What an agent is told of how far each bit must stick out of the holder, run against
// the app's own reducer, with a core that gives a made-up file and stock.

import { describe, expect, it, vi } from "vitest";

const STICK = [
  { number: 1, toolId: "m", name: "Ø6", least: 14, most: 46, fits: true, said: "\"Ø6\" must stick out 14 to 46 mm." },
  { number: 2, toolId: "v", name: "V", least: 30, most: 40, said: null, fits: false },
];
const BUILT = { fileName: "p.nc", gcode: "", stock: { width: 200, height: 150, thickness: 18 }, stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, perTool: [] }, before: [STICK[0].said], warnings: [], notes: [], narrow: [], stickOut: STICK };
const BARE = { ...BUILT, stickOut: undefined };

const STEPS = (ids: string[]) => ({
  cell: 1, nx: 1, ny: 1, simulatedCell: 1, thickness: 18, glued: [], snapshots: [],
  files: [{ stepIds: ids, built: BUILT, complete: true, errors: [], problems: [] }],
  parts: [{ stepId: ids[0], built: BARE, errors: [], problems: [] }],
  steps: ids.map((stepId) => ({ stepId, byHand: false, file: 0, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: BUILT.stats, path: new Float32Array() })),
});

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string, project: { steps: { id: string }[] }) =>
      method === "previewPart"
        ? Promise.resolve({ built: BUILT, problems: [], checks: [] })
        : method === "stockTimeline"
          ? Promise.resolve(STEPS(project.steps.map((s) => s.id)))
          : Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string) => (method === "exportSteps" ? Promise.resolve(BUILT) : Promise.reject(new Error("no core in a test"))),
  },
}));

import type { Design, Project, Step, Tool } from "../core/types";
import { newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const endMill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, cutting: [row] } as unknown as Tool;

/** A stock with one drawn square and two pockets of it. */
function app(): Host {
  const design: Design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: [[5, 5], [35, 5], [35, 25], [5, 25]], holes: [] }] };
  const pocket = (id: string): Step => ({ ...newStep("pocket", [0], [], initial.project.setup), id, name: id, task: { type: "pocket", depth: 2, pattern: "offset", clearingToolIds: ["m"] } });
  const project = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 }, steps: [pocket("p"), pocket("q")] } as Project;
  let state: AppState = { ...initial, ready: true, tools: [endMill], project };
  return {
    state: () => state,
    preview: (action: Action) => reducer(state, action),
    apply: async (action: Action) => (state = reducer(state, action)),
  };
}

const run = async (host: Host, name: string, input: Record<string, unknown>) => (await runCommand(name, input, host)) as Record<string, any>;

describe("an agent told how far each bit must stick out", () => {
  it("is given it with a step's file when it builds the step", async () => {
    const built = await run(app(), "step_build", { id: "p" });
    expect(built.parts.pocket.stickOut).toEqual(STICK);
    expect(built.parts.pocket.before).toEqual([STICK[0].said]);
  });

  it("is given it with each file of the stock step by step, and none where the core gives none", async () => {
    const timeline = await run(app(), "timeline_build", {});
    expect(timeline.files[0].stickOut).toEqual(STICK);
    expect(timeline.parts[0]).not.toHaveProperty("stickOut");
  });

  it("is given it with the files it exports, a bit no seating works for with fits false", async () => {
    const exported = await run(app(), "gcode_export", {});
    expect(exported.made[0].stickOut).toEqual(STICK);
    expect(exported.made[0].stickOut[1]).toMatchObject({ said: null, fits: false });
  });
});
