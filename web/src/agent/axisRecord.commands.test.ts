// Nothing is recorded as made of a file that was not given out: what a tied step cut stays unrecorded after step_build and
// timeline_build. The core is made up: a file with a line that holds it back, and what a step cuts.

import { describe, expect, it, vi } from "vitest";

const made = vi.hoisted(() => ({ notGivenOut: undefined as string | undefined, refuses: undefined as string | undefined }));
const file = () => ({ fileName: "p.nc", gcode: "", stock: { width: 200, height: 150, thickness: 18 }, stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, perTool: [] }, before: [], warnings: [], notes: [], narrow: [], ...(made.notGivenOut ? { notGivenOut: made.notGivenOut } : {}) });

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string, project: { steps: { id: string }[] }) => {
      if (method === "previewPart") return Promise.resolve({ built: file(), problems: [] });
      const stepId = project.steps[0].id;
      return Promise.resolve({
        cell: 1, nx: 1, ny: 1, simulatedCell: 1, thickness: 18, glued: [], parts: [], snapshots: [],
        files: [{ stepIds: [stepId], built: file(), complete: !made.refuses, errors: [], problems: [] }],
        steps: [{ stepId, byHand: false, file: 0, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: file().stats, path: new Float32Array() }],
      });
    },
    cancel: () => undefined,
    call: (method: string) => {
      if (method === "exportSteps") return Promise.reject(new Error(made.refuses));
      if (method === "modelMapsLacking" || method === "buildPartsLacking") return Promise.resolve([]);
      if (method === "stepCuts") return Promise.resolve({ cuts: [{ shape: 11, start: 6, depth: 11, through: false, side: "inside", recorded: [6, 11] }] });
      return Promise.reject(new Error("no core in a test"));
    },
  },
}));

import type { Project, Step, Tool } from "../core/types";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { HELD_LINES } from "../components/givenOut";
import { runCommand } from "./commands";
import type { Host } from "./host";

const mill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, cutting: [{ material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 }] } as unknown as Tool;
const square: [number, number][] = [[40, 40], [60, 40], [60, 60], [40, 60]];

function app() {
  const step = { id: "p", name: "Pocket 1", material: "hardwood", regionIds: [11], task: { type: "pocket", depth: 3, clearingToolIds: ["m"], fromModel: {} } } as unknown as Step;
  const design = {
    sourceName: "", width: 200, height: 150, scale: 1, mirror: false,
    regions: [{ id: 11, layer: 1, outer: square, holes: [], feature: { model: 1, key: "area@pocket", kind: "area", floor: 7, top: 12 } }],
    layers: [{ id: 1, name: "part", locked: true, model: 1 }],
    models: [{ id: 1, fingerprint: "a".repeat(64), name: "part.step", up: "+z", at: [20, 30], size: [80, 60, 12] }],
  };
  const project = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 }, steps: [step] } as unknown as Project;
  let state: AppState = { ...initial, ready: true, tools: [mill], project };
  const applied: string[] = [];
  const host: Host & { applied: string[] } = {
    applied,
    state: () => state,
    preview: (action: Action) => reducer(state, action),
    apply: async (action: Action) => (applied.push(action.type), (state = reducer(state, action))),
  };
  return host;
}

describe("what is recorded as made", () => {
  for (const [command, input] of [["step_build", { id: "p" }], ["timeline_build", {}]] as const) {
    it(`is recorded by ${command} of a file given out, and not of one that is not`, async () => {
      made.notGivenOut = undefined;
      const given = app();
      await runCommand(command, input, given);
      expect(given.applied).toContain("recordBuilt");
      made.notGivenOut = "Not given out.";
      const locked = app();
      await runCommand(command, input, locked);
      expect(locked.applied).not.toContain("recordBuilt");
    });
  }
});

describe("a file the core holds back", () => {
  it("is listed by gcode_export with its line, not written, and its run is not logged", async () => {
    made.notGivenOut = HELD_LINES[0];
    const host = app();
    const out = (await runCommand("gcode_export", {}, host)) as any;
    expect(out.files).toEqual([]);
    expect(out.notGivenOut).toHaveLength(1);
    expect(out.notGivenOut[0]).toMatchObject({ notGivenOut: HELD_LINES[0], steps: ["Pocket 1"], fileName: "p.nc" });
    await expect(runCommand("step_log_run", { id: "p", dryRun: true }, host)).rejects.toThrow(`Nothing was logged. ${HELD_LINES[0]}`);
    made.notGivenOut = undefined;
  });

  it("is said so where the joined file is refused in such a line, and not made for any other reason", async () => {
    for (const line of HELD_LINES) {
      made.refuses = line;
      const out = (await runCommand("gcode_export", {}, app())) as any;
      expect(out.notGivenOut).toEqual([{ steps: ["Pocket 1"], notGivenOut: line }]);
      expect(out.notMade).toEqual([]);
    }
    made.refuses = "Pocket 1: no tool.";
    const out = (await runCommand("gcode_export", {}, app())) as any;
    expect(out).not.toHaveProperty("notGivenOut");
    expect(out.notMade).toEqual([{ steps: ["Pocket 1"], errors: ["Pocket 1: no tool."] }]);
    made.refuses = undefined;
  });
});
