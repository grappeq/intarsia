// What the agent's step_log_run and the page's "Log a run…" share: why a run is refused, which files are taken, and the write.
import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined, call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Host } from "../agent/host";
import type { Project, Step, Tool } from "../core/types";
import { DEFAULT_SETUP, defaultInlay } from "./model";
import type { RunFile, RunGroup } from "./runLog";
import { initial, reducer, type Action, type AppState, type Output } from "./store";
import { RunNotKept, RunRefused, refusedSaid, shownFor, stepRun, writeRun } from "./stepRun";
import { freshTabs } from "./tabPlaces";
import { tasks } from "./tasks";
import { generateKey } from "./work";

const AT = { rpm: 12000, feed: 1000, plunge: 300, stepover: 1.2, stepdown: 1 };
const mill = { id: "m", name: "Ø6×18 2F", kind: "flat_end", diameter: 6, shankDiameter: 6, cutting: [{ material: "hardwood", ...AT }] } as Tool;

describe("why a run is refused", () => {
  const unmade = (name: string, why: string): RunFile => ({ part: name === "plug" ? "plug" : "pocket", name, file: null, refused: `The ${name} could not be made: ${why}`, rows: [] });
  it("says the step's errors once for the parts they kept from being made", () => {
    expect(refusedSaid([unmade("pocket", "Too deep."), unmade("plug", "Too deep.")])).toBe("The pocket and plug could not be made: Too deep.");
    expect(refusedSaid([unmade("pocket", "Too deep."), unmade("plug", "No board.")])).toBe("The pocket could not be made: Too deep. The plug could not be made: No board.");
  });
  it("gives a file's problems as they are, and nothing for files that are fine", () => {
    const problem: RunFile = { part: "pocket", name: "pocket", file: "p.nc", refused: "The simulation found a problem in p.nc, and a file with problems is not one to run: line 3: x", rows: [] };
    const fine: RunFile = { part: "plug", name: "plug", file: "q.nc", refused: null, rows: [] };
    expect(refusedSaid([problem, fine])).toBe(problem.refused);
    expect(refusedSaid([fine])).toBe("");
  });
});

function app(tools: Tool[] = [mill]) {
  const step = { id: "j", name: "Pocket", material: "hardwood", regionIds: [0], setup: DEFAULT_SETUP, task: { ...defaultInlay("pocket"), clearingToolIds: ["m"] } } as Step;
  let state: AppState = { ...initial, ready: true, tools, project: { ...initial.project, steps: [step] } as Project };
  const host: Host = { state: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return { host, step };
}

describe("the files a run is logged from", () => {
  it("are those on screen when they are the step's, of the project as it is but for logs, and not being made", async () => {
    const { host, step } = app();
    const out = { stepId: "j", project: host.state().project, parts: {}, errors: [] } as unknown as Output;
    await host.apply({ type: "setOutput", output: out });
    expect(shownFor(host.state(), step)).toBe(out);
    expect(shownFor(host.state(), { ...step, id: "other" })).toBeNull();
    const task = tasks.start({ key: generateKey("j"), label: "x" });
    expect(shownFor(host.state(), step)).toBeNull();
    task.end();
    await host.apply({ type: "updateProject", update: (p) => ({ ...p, name: "Renamed" }) });
    expect(shownFor(host.state(), step)).toBeNull();
  });
});

describe("a file the stock, step by step, says not to run", () => {
  const rapid = { kind: "rapid", line: 7, message: "A rapid move goes through the stock." };
  const shank = { kind: "shank", line: 9, message: "the shank meets material." };
  const preview = (fileName: string, problems: unknown[] = []) => ({ built: { fileName, stats: { perTool: [] } }, problems, checks: [] });
  const found = (problems: unknown[] = [], errors: string[] = []) => ({ stepId: "j", problems, errors, warnings: [], checks: [] });
  const inlay = () => {
    const { host } = app();
    const step = { id: "j", name: "Rose", material: "hardwood", regionIds: [0], setup: DEFAULT_SETUP, task: defaultInlay("vcarve") } as Step;
    void host.apply({ type: "updateProject", update: (p) => ({ ...p, steps: [step] }) });
    const out = { stepId: "j", project: host.state().project, parts: { pocket: preview("p.nc"), plug: preview("q.nc") }, errors: [] } as unknown as Output;
    const list = (steps: unknown[], parts: unknown[]) => host.apply({ type: "setTimeline", timeline: { project: out.project, result: { steps, parts }, errors: [] } as never });
    // The list is pointed at another project by the files' making, as recording what was cut does.
    const make = async () => {
      await host.apply({ type: "setTimeline", timeline: null });
      return out;
    };
    const refusals = async () => (await stepRun(host, step, make)).files.map((f) => f.refused);
    return { list, refusals };
  };

  it("is refused in the card's words, each part by what the list holds for it, as it was before the files were made", async () => {
    const { list, refusals } = inlay();
    await list([found([rapid, shank])], [found([], ["It cannot be cut."])]);
    const said = await refusals();
    expect(said).toEqual([
      "Stock, step by step finds problems in p.nc. Do not run this file: 1 rapid move through material; The shank meets material.",
      "Stock, step by step finds problems in q.nc. Do not run this file: It cannot be cut.",
    ]);
    const files = said.map((refused, i): RunFile => ({ part: i ? "plug" : "pocket", name: i ? "plug" : "pocket", file: "x", refused, rows: [] }));
    expect(refusedSaid(files)).toBe(said.join(" "));
  });

  it("is not refused where the list is not known, or finds nothing", async () => {
    const { list, refusals } = inlay();
    expect(await refusals()).toEqual([null, null]);
    await list([found()], [found()]);
    expect(await refusals()).toEqual([null, null]);
  });
});

describe("the write", () => {
  const group: RunGroup = { toolId: "m", tool: "Ø6×18 2F", row: "hardwood", parts: ["pocket"], files: ["p.nc"], minutes: 4.04, at: AT, changed: [], cutOut: false };
  const said = { project: "Chessboard", step: "Pocket", date: "2026-12-05", text: "" };
  it("adds the entries to the tool list and gives their places", async () => {
    const { host } = app();
    const first = await writeRun(host, [group], said);
    const second = await writeRun(host, [group], said);
    expect([first[0].place, second[0].place]).toEqual([0, 1]);
    expect(host.state().tools[0].cutting[0].log).toEqual([first[0].entry, second[0].entry]);
    expect(first[0].entry).toEqual({ date: "2026-12-05", at: AT, minutes: 4, run: { project: "Chessboard", step: "Pocket", files: ["p.nc"] }, text: "" });
  });
  it("is not kept when a save elsewhere kept the list without it, even with the same entry there before", async () => {
    const { host } = app();
    await writeRun(host, [group], said);
    const before = host.state().tools;
    host.toolsSaved = async () => void (await host.apply({ type: "setTools", tools: before }));
    await expect(writeRun(host, [group], said)).rejects.toBeInstanceOf(RunNotKept);
  });
});

describe("a write refused", () => {
  const group: RunGroup = { toolId: "m", tool: "Ø6×18 2F", row: "hardwood", parts: ["pocket"], files: ["p.nc"], minutes: 4.04, at: AT, changed: [], cutOut: false };
  const said = { project: "Chessboard", step: "Pocket", date: "2026-12-05", text: "" };
  const refused = async (host: Host, logged: RunGroup[], why: string) => {
    const before = host.state().tools;
    const e = await writeRun(host, logged, said).catch((e: unknown) => e);
    expect(e).toBeInstanceOf(RunRefused);
    expect((e as Error).message).toBe(why);
    expect(host.state().tools).toBe(before);
  };
  it("writes nothing when a tool or row was taken from the list since the form opened, or nothing is to be logged", async () => {
    await refused(app([]).host, [group], '"Ø6×18 2F" is no longer in the tool list.');
    await refused(app([{ ...mill, cutting: [{ material: "walnut", ...AT }] }]).host, [group], '"Ø6×18 2F" has no hardwood row in the tool list now.');
    // One row gone among others: none is written.
    await refused(app([mill]).host, [group, { ...group, toolId: "v", tool: "60° V" }], '"60° V" is no longer in the tool list.');
    await refused(app().host, [], "No row of the tool list is to be logged.");
  });
  it("writes nothing over the limit an entry holds", async () => {
    await refused(app().host, [{ ...group, minutes: 10000.06 }], '"Ø6×18 2F" ran 10000.1 min on its hardwood row in p.nc, more than the 10000 an entry holds.');
  });
});

describe("the project as a run is logged", () => {
  it("stays the same object, so the files on screen, their tabs and the worked-out stock stay fresh; a change of numbers does not", async () => {
    const { host } = app();
    // The project takes its copies of the tool list's tools first.
    await host.apply({ type: "setTools", tools: [mill] });
    const project = host.state().project;
    expect(project.tools).toEqual([mill]);
    const tab = { at: [0, 0], width: 6, thickness: 2 };
    const out = { stepId: "j", project, parts: { pocket: { built: { tabs: [tab] } } }, errors: [] } as unknown as Output;
    await host.apply({ type: "setOutput", output: out });
    const group: RunGroup = { toolId: "m", tool: "Ø6×18 2F", row: "hardwood", parts: ["pocket"], files: ["p.nc"], minutes: 4, at: AT, changed: [], cutOut: false };
    await writeRun(host, [group], { project: "Chessboard", step: "Pocket", date: "2026-12-05", text: "" });
    expect(host.state().tools[0].cutting[0].log).toHaveLength(1);
    expect(host.state().project).toBe(project);
    expect(freshTabs(host.state().output, "j", host.state().project)).toEqual([{ part: "pocket", tab }]);
    // A row's numbers changed: the project is another, and what was made of it old.
    await host.apply({ type: "setTools", tools: [{ ...mill, cutting: [{ ...mill.cutting[0], feed: 900 }] }] });
    expect(host.state().project).not.toBe(project);
    expect(host.state().project.tools[0].cutting[0].feed).toBe(900);
    expect(freshTabs(host.state().output, "j", host.state().project)).toBeNull();
  });
});
