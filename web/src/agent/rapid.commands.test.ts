// What an agent is told of a rapid move through material: its kind and place, what it lies over and the cause where it is certain,
// run against the app's own reducer, with a core that gives a made-up file, stock and cuts.

import { describe, expect, it, vi } from "vitest";

const at = (x: number, y: number) => ({ from: [x, y, 5], to: [x, y, -1.35], tool: 2, x, y, stood: -0.4, bit: -1.35 });
const RAPIDS = [
  { line: 10, message: "A rapid move goes through the stock.", kind: "rapid", at: at(20, 20) },
  { line: 20, message: "A rapid move goes through the stock.", kind: "rapid", at: at(70, 20) },
  { line: 30, message: "A cut goes below the board.", kind: "bottom" },
];
const BUILT = { fileName: "p.nc", gcode: "", stock: { width: 200, height: 150, thickness: 18 }, stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, perTool: [] }, before: [], warnings: [], notes: [], narrow: [] };
const CUTS = [{ shape: 13, start: 0, depth: 10, through: false, levels: [{ key: "d", letter: "D", start: 0, depth: 10, through: false, recorded: [0, 10], part: { start: 0, depth: 10, through: false } }, { key: "e", letter: "E", start: 0, depth: 10, through: false, recorded: [0, 10], part: { start: 0, depth: 10, through: false } }] }];

const STEPS = (ids: string[]) => ({
  cell: 1, nx: 1, ny: 1, simulatedCell: 1, thickness: 18, glued: [], snapshots: [],
  files: [{ stepIds: ids, built: BUILT, complete: true, errors: [], problems: RAPIDS }],
  parts: [],
  steps: ids.map((stepId) => ({ stepId, byHand: false, file: 0, problems: RAPIDS, errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: BUILT.stats, path: new Float32Array() })),
});

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string, project: { steps: { id: string }[] }) =>
      method === "previewPart" ? Promise.resolve({ built: BUILT, problems: RAPIDS, checks: [] }) : method === "stockTimeline" ? Promise.resolve(STEPS(project.steps.map((s) => s.id))) : Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string) => (method === "stepCuts" ? Promise.resolve({ cuts: CUTS }) : method === "modelMapsLacking" || method === "buildPartsLacking" ? Promise.resolve([]) : Promise.reject(new Error("no core in a test"))),
  },
}));

import type { Design, Project, Step, Tool } from "../core/types";
import { newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { withEnd } from "../model/depths";
import { withTie } from "../model/tie";
import { runCommand } from "./commands";
import type { Host } from "./host";
import { problemsSaid } from "./rapidProblems";

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const endMill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, cutting: [row] } as unknown as Tool;
const rect = (x0: number, y0: number, x1: number, y1: number) => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] as [number, number][];

/** A part's outline with two levels, D and E, and a pocket on it tied to the model: with From 1.35 typed for both, or none. */
function app(from: number | null): Host {
  const feature = { model: 1, key: "k", kind: "outline" as const, floor: 0, areas: [{ key: "d", outer: rect(10, 10, 50, 50), floor: 3 }, { key: "e", outer: rect(60, 10, 100, 50), floor: 1 }] };
  const design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 13, layer: 1, outer: rect(0, 0, 120, 100), holes: [], feature }], layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }], models: [{ id: 1, fingerprint: "0".repeat(64), name: "bracket.step", up: "z", at: [0, 0], size: [120, 100, 18] }] } as unknown as Design;
  let step: Step = { ...withTie(newStep("pocket", [13], [], initial.project.setup), {}), id: "p", name: "p" };
  if (from !== null) for (const key of ["d", "e"]) step = withEnd(step, { shape: 13, key }, "start", from);
  const project = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 }, steps: [{ ...step, task: { ...step.task, clearingToolIds: ["m"] } }] } as Project;
  let state: AppState = { ...initial, ready: true, tools: [endMill], project };
  return { state: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
}

const run = async (host: Host, name: string, input: Record<string, unknown>) => (await runCommand(name, input, host)) as Record<string, any>;

describe("an agent told of a rapid move through material", () => {
  it("is given each problem's kind and place, what it lies over and the cause, when it builds the step", async () => {
    const built = await run(app(1.35), "step_build", { id: "p" });
    const pocket = built.parts.pocket;
    expect(pocket.problemCount).toBe(3);
    expect(pocket.problems.map((p: { kind: string; over?: string }) => [p.kind, p.over])).toEqual([["rapid", "Level D"], ["rapid", "Level E"], ["bottom", undefined]]);
    expect(pocket.problems[0].at).toEqual(at(20, 20));
    expect(pocket.cause).toBe("From 1.35 mm is typed for levels D and E. Material stands higher there.");
  });

  it("is given the same for each step of the stock step by step, and nothing of the cause where it is not certain", async () => {
    const timeline = await run(app(1.35), "timeline_build", {});
    expect(timeline.steps[0].problems.map((p: { over?: string }) => p.over)).toEqual(["Level D", "Level E", undefined]);
    expect(timeline.steps[0].cause).toContain("From 1.35 mm is typed");
    // The file's problems, of several steps, are given their kind and place only.
    expect(timeline.files[0].problems[0]).toMatchObject({ kind: "rapid", at: at(20, 20) });
    expect(timeline.files[0].problems[0]).not.toHaveProperty("over");
    const none = await run(app(null), "step_build", { id: "p" });
    expect(none.parts.pocket.problems[0].over).toBe("Level D");
    expect(none.parts.pocket).not.toHaveProperty("cause");
  });
});

describe("what a list of problems is told as", () => {
  it("passes the problems through as they are, with no cause, where no moves are given", () => {
    expect(problemsSaid(RAPIDS as never)).toEqual({ problemCount: 3, problems: RAPIDS });
    expect(problemsSaid([])).toEqual({ problemCount: 0 });
  });

  it("tells at most twenty", () => {
    const many = Array.from({ length: 30 }, (_, line) => ({ line, message: "m", kind: "bottom" as const }));
    expect(problemsSaid(many).problems).toHaveLength(20);
    expect(problemsSaid(many).problemCount).toBe(30);
  });
});
