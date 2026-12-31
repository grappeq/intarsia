// What an agent is told of a piece the simulation finds cut free, run against
// the app's own reducer, with a core that gives a made-up file and stock.

import { describe, expect, it, vi } from "vitest";

/** As the core says them (crates/inlay-core/src/sim/mod.rs), of the stock and of a board of its own. */
const FREED = "One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm: it is loose once cut and can be thrown by the tool.";
const ON_BOARD = "2 pieces are cut free, the largest about 30 by 20 mm, with its middle at X 21 Y 16 mm on its board: they are loose once cut and can be thrown by the tool.";
const OWN = "The outlines are too short for tabs, so none are left.";
/** Of a bar cut through that a second chuck holds on: it belongs to the file too (crates/inlay-core/src/sim/on_a_bar.rs). */
const HELD = "The bar is cut through: the second chuck alone holds the piece from 50 mm from the jaws' tips on, and nothing drives that piece.";
/** Of how a step went on the stock, and not of its file. */
const FACING = "The material stands 1 mm above the surface where this facing cuts, but its first pass starts 1 mm below it: the tool would go 2 mm into the material at once.";
const BUILT = { fileName: "p.nc", gcode: "", stock: { width: 200, height: 150, thickness: 18 }, stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, perTool: [] }, before: [], warnings: [OWN], notes: [], narrow: [] };

/**
 * The stock step by step of a project whose two steps, in one file, each say they cut the same piece free, the first with a
 * warning of how it went beside it; the first has a board of its own that cuts two free, the second one from a core that
 * gives no checks.
 */
const STEPS = (ids: string[]) => ({
  cell: 1, nx: 1, ny: 1, simulatedCell: 1, thickness: 18, glued: [], snapshots: [],
  files: [{ stepIds: ids, built: BUILT, complete: true, errors: [], problems: [] }],
  parts: [
    { stepId: ids[0], built: BUILT, errors: [], problems: [], checks: [ON_BOARD] },
    { stepId: ids[1], built: BUILT, errors: [], problems: [] },
  ],
  steps: ids.map((stepId, k) => ({ stepId, byHand: false, file: 0, problems: [], errors: [], warnings: k === 0 ? [FREED, FACING] : [FREED, HELD], seat: null, startsAbove: null, suppressed: false, stats: BUILT.stats, path: new Float32Array() })),
});

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string, project: { steps: { id: string }[] }) =>
      method === "previewPart"
        ? Promise.resolve({ built: BUILT, problems: [], checks: [FREED] })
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

describe("an agent told what the simulation finds cut free", () => {
  it("is told it among a step's warnings when it builds the step, after the file's own", async () => {
    const built = await run(app(), "step_build", { id: "p" });
    expect(built.parts.pocket.warnings).toEqual([OWN, FREED]);
  });

  it("is told it among the step's warnings in the stock step by step, and of a board of its own among its file's", async () => {
    const timeline = await run(app(), "timeline_build", {});
    expect(timeline.steps[0].warnings).toEqual([FREED, FACING]);
    expect(timeline.parts[0].warnings).toEqual([OWN, ON_BOARD]);
    // From a core that gives no checks: the file's own alone.
    expect(timeline.parts[1].warnings).toEqual([OWN]);
    // The stock's file says only its own: the step it is of says it.
    expect(timeline.files[0].warnings).toEqual([OWN]);
  });

  it("is told with the files it exports what they cut free, once, and nothing else of how their steps went", async () => {
    const exported = await run(app(), "gcode_export", {});
    expect(exported.made.map((m: { warnings: string[] }) => m.warnings)).toEqual([
      [OWN, FREED, HELD],
      [OWN, ON_BOARD],
      [OWN],
    ]);
    // A stretch of the file alone, joined anew: the same.
    const one = await run(app(), "gcode_export", { stepIds: ["p"], parts: false });
    expect(one.made.map((m: { warnings: string[] }) => m.warnings)).toEqual([[OWN, FREED]]);
  });
});
