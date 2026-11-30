// Recording what a tied step cut at a Generate, through the app's own
// reducer: the files just made stay fresh (staleness is told by identity),
// an edit after it makes them stale as before, and undo and redo keep it.

import { describe, expect, it, vi } from "vitest";

/** What the made-up core answers of a step's cuts, by step id. */
const answers = new Map<string, unknown>();
vi.mock("../core/client", () => ({
  core: {
    call: async (name: string, _project: unknown, stepId: string) => {
      if (name !== "stepCuts") throw new Error("no core in a test");
      const answer = answers.get(stepId);
      if (answer instanceof Error) throw answer;
      return answer ?? null;
    },
  },
}));

import type { DesignRegion, Project, Step } from "../core/types";
import { newProject, newStep } from "./model";
import { initial, reducer, type Action, type AppState, type Output, type Timeline } from "./store";
import { buildBegins, builtByOutput, recordBuilt, recordTimeline } from "./work";

const sq = (id: number, x: number) => ({ id, outer: [[x, 0], [x + 10, 0], [x + 10, 10], [x, 10]], holes: [] });

function opened(): AppState {
  const blank = newProject("Bracket");
  const design = { sourceName: "", width: 100, height: 100, scale: 1, mirror: false, regions: [sq(10, 0), sq(11, 20), sq(12, 40)] } as unknown as Project["design"];
  const made = newStep("pocket", [10, 11], [], blank.setup);
  const pocket = { ...made, id: "pocket", task: { ...made.task, fromModel: {} } } as Step;
  const drawn = { ...newStep("pocket", [12], [pocket], blank.setup), id: "drawn" } as Step;
  const project = { ...blank, design, steps: [pocket, drawn] };
  return reducer(initial, { type: "loaded", tools: [], lists: {}, home: "browser", machine: initial.machine, defaults: initial.defaults, project, projects: [], folders: [], route: null } as Action);
}

/** The store as the app has it, its actions applied one after another. */
function app(state = opened()) {
  let now = state;
  const apply = (action: Action) => void (now = reducer(now, action));
  return { now: () => now, apply };
}

const stockOf = (s: AppState, id = "pocket") => (s.project.steps.find((j) => j.id === id)?.task as { fromModel?: { builtStock?: number } }).fromModel?.builtStock;
/** The project with a second tied step, on shape 12. */
function withTwoTied(): AppState {
  const state = opened();
  const other = { ...state.project.steps[0], id: "other", regionIds: [12] };
  return { ...state, project: { ...state.project, steps: [state.project.steps[0], other] } };
}
const builtOf = (s: AppState, id = "pocket") => (s.project.steps.find((j) => j.id === id)?.task as { fromModel?: { built?: unknown } }).fromModel?.built;
const outputOf = (project: Project): Output => ({ stepId: "pocket", project, parts: { pocket: {} as never }, errors: [], fit: null, fitErrors: [] });
const timelineOf = (project: Project): Timeline => ({ project, result: null, errors: [] });
/** A recording of files begun at `begun`, in a stock 18 mm thick unless said. */
const rec = (project: Project, built: Record<string, Record<string, [number, number]>>, begun: number, stock = 18): Action => ({ type: "recordBuilt", projectId: project.id, built, stock, begun });
const nudge = (p: Project): Project => ({ ...p, design: { ...p.design!, regions: p.design!.regions.map((r) => (r.id === 10 ? { ...r, outer: r.outer.map(([x, y]) => [x + 1, y] as [number, number]) } : r)) } });

describe("recording what a tied step cut, in the store", () => {
  it("keeps the files just made and the stock step by step fresh: they are of the project as it then is", () => {
    const host = app();
    const made = host.now().project;
    host.apply({ type: "setOutput", output: outputOf(made) });
    host.apply({ type: "setTimeline", timeline: timelineOf(made) });
    const parts = host.now().output?.parts;
    host.apply(rec(made, { pocket: { "10": [0, 6], "11": [6, 18] } }, 1));
    const now = host.now();
    expect(now.project).not.toBe(made);
    expect(builtOf(now)).toEqual({ "10": [0, 6], "11": [6, 18] });
    expect(stockOf(now)).toBe(18);
    // Not stale: what was made, by identity, is the project as it is.
    expect(now.output?.project).toBe(now.project);
    expect(now.timeline?.project).toBe(now.project);
    expect(now.output?.parts).toBe(parts);
    // An edit after it makes them stale, as any edit does.
    host.apply({ type: "editDrawing", update: nudge });
    expect(host.now().output?.project).not.toBe(host.now().project);
    expect(host.now().timeline?.project).not.toBe(host.now().project);
  });

  it("leaves what was made of an older project stale, and changes nothing for another project, or for what is recorded already", () => {
    const host = app();
    const old = host.now().project;
    host.apply({ type: "setOutput", output: outputOf(old) });
    host.apply({ type: "updateStep", id: "drawn", update: (j) => ({ ...j, name: "Renamed" }) });
    host.apply(rec(old, { pocket: { "10": [0, 6] } }, 1));
    expect(host.now().output?.project).toBe(old);
    const before = host.now();
    host.apply({ ...rec(old, { pocket: { "10": [0, 1] } }, 2), projectId: "another" } as Action);
    expect(host.now()).toBe(before);
    host.apply(rec(old, { pocket: { "10": [0, 6] } }, 1));
    expect(host.now()).toBe(before);
  });

  it("keeps the newer of two recordings, whichever ends first: one of files begun earlier is not written over one begun later", () => {
    // Generate (slow), an edit, Generate again: the second ends first, then the first.
    const late = app();
    late.apply(rec(late.now().project, { pocket: { "10": [0, 7] } }, 2));
    const newer = late.now();
    late.apply(rec(late.now().project, { pocket: { "10": [0, 6] } }, 1));
    expect(late.now()).toBe(newer);
    expect(builtOf(late.now())).toEqual({ "10": [0, 7] });
    // In the order they began: the later one is written over the earlier.
    const inOrder = app();
    inOrder.apply(rec(inOrder.now().project, { pocket: { "10": [0, 6] } }, 1));
    inOrder.apply(rec(inOrder.now().project, { pocket: { "10": [0, 7] } }, 2));
    expect(builtOf(inOrder.now())).toEqual({ "10": [0, 7] });
    // The newer files, made of the project as it is, stay fresh when the older recording comes after them.
    const fresh = app();
    fresh.apply({ type: "editDrawing", update: nudge });
    fresh.apply({ type: "setOutput", output: outputOf(fresh.now().project) });
    fresh.apply(rec(fresh.now().project, { pocket: { "10": [0, 7] } }, 4));
    const shown = fresh.now().output;
    fresh.apply(rec(fresh.now().project, { pocket: { "10": [0, 6] } }, 3));
    expect(fresh.now().output).toBe(shown);
    expect(fresh.now().output?.project).toBe(fresh.now().project);
    // Another step's recording is its own: it is not held back by this one's.
    const two = app(withTwoTied());
    two.apply(rec(two.now().project, { pocket: { "10": [0, 7] } }, 5));
    two.apply(rec(two.now().project, { other: { "12": [0, 2] }, pocket: { "10": [0, 6] } }, 4));
    expect(builtOf(two.now())).toEqual({ "10": [0, 7] });
    expect(builtOf(two.now(), "other")).toEqual({ "12": [0, 2] });
  });

  it("forgets which recording was the latest when another project is opened", () => {
    const host = app();
    host.apply(rec(host.now().project, { pocket: { "10": [0, 7] } }, 9));
    host.apply({ type: "openProject", project: opened().project });
    host.apply(rec(host.now().project, { pocket: { "10": [0, 6] } }, 1));
    expect(builtOf(host.now())).toEqual({ "10": [0, 6] });
  });

  it("is no step to undo, and undo and redo of the drawing keep it, as they keep the steps", () => {
    const host = app();
    host.apply({ type: "editDrawing", update: nudge });
    const undo = host.now().undo;
    host.apply(rec(host.now().project, { pocket: { "10": [0, 6] } }, 1));
    expect(host.now().undo).toBe(undo);
    expect(host.now().redo).toEqual([]);
    host.apply({ type: "undoDrawing" });
    // The drawing goes back; what the step cut when it was last generated stays: its files are those still.
    expect(host.now().project.design?.regions[0].outer[0]).toEqual([0, 0]);
    expect(builtOf(host.now())).toEqual({ "10": [0, 6] });
    host.apply({ type: "redoDrawing" });
    expect(host.now().project.design?.regions[0].outer[0]).toEqual([1, 0]);
    expect(builtOf(host.now())).toEqual({ "10": [0, 6] });
  });

  it("has no key for a shape once it leaves the step or the drawing, however it left", () => {
    const host = app();
    host.apply(rec(host.now().project, { pocket: { "10": [0, 6], "11": [6, 18] } }, 1));
    // Taken out of the step, as a click does.
    host.apply({ type: "setActiveStep", id: "pocket" });
    host.apply({ type: "clickRegion", id: 11 });
    expect(host.now().project.steps[0].regionIds).toEqual([10]);
    expect(builtOf(host.now())).toEqual({ "10": [0, 6] });
    // Deleted from the drawing, while the step still names it: and a new shape given its number then speaks for nothing.
    const other = app();
    other.apply(rec(other.now().project, { pocket: { "10": [0, 6], "11": [6, 18] } }, 1));
    other.apply({ type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, regions: p.design!.regions.filter((r) => r.id !== 11) } }) });
    expect(builtOf(other.now())).toEqual({ "10": [0, 6] });
    other.apply({ type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, regions: [...p.design!.regions, sq(11, 60) as unknown as DesignRegion] } }) });
    expect(builtOf(other.now())).toEqual({ "10": [0, 6] });
  });
});

describe("recording, as the page does it after its files are made", () => {
  it("asks the core for each tied step's pairs and writes those that are pairs, for the step's present shapes, with the stock it was cut in", async () => {
    const host = app();
    answers.set("pocket", { cuts: [{ shape: 10, start: 0, depth: 6, through: false, recorded: [0, 6] }, { shape: 11, start: 0, depth: 6, through: false, nothingToCut: "Nothing.", recorded: null }] });
    await recordBuilt(host.now().project, ["pocket", "drawn"], host.apply, buildBegins());
    expect(builtOf(host.now())).toEqual({ "10": [0, 6] });
    expect(stockOf(host.now())).toBe(host.now().project.base.thickness);
    // The step on drawn shapes is not tied: nothing of it.
    expect(builtOf(host.now(), "drawn")).toBeUndefined();
  });

  it("counts on: a build begun later has the larger count", () => {
    const a = buildBegins();
    expect(buildBegins()).toBeGreaterThan(a);
  });

  it("records nothing where the core refuses or fails, or is a core that gives no pairs", async () => {
    for (const answer of [{ refused: ["Shape 11 is lost from the part. Take it out first."] }, new Error("The core failed."), { cuts: [{ shape: 10, start: 0, depth: 6, through: false }] }, null]) {
      answers.set("pocket", answer);
      const host = app();
      const before = host.now();
      await recordBuilt(before.project, ["pocket"], host.apply, buildBegins());
      expect(host.now()).toBe(before);
    }
  });

  it("is for the step of an output whose every part was made, and for no step of a refused one", () => {
    const project = opened().project;
    expect(builtByOutput(outputOf(project))).toEqual(["pocket"]);
    expect(builtByOutput({ ...outputOf(project), errors: ["No end mill is chosen."] })).toEqual([]);
    expect(builtByOutput({ ...outputOf(project), parts: {} })).toEqual([]);
  });

  it("is for nothing of a stock step by step that could not be worked out", async () => {
    const host = app();
    const before = host.now();
    await recordTimeline({ project: before.project, result: null }, host.apply, buildBegins());
    expect(host.now()).toBe(before);
  });
});
