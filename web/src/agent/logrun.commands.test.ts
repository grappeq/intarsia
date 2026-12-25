// step_log_run logs a run of a step's files with the cutting rows that cut in them, run against the app's own reducer, with a
// core that gives made-up files; and tool_log_cut corrects such an entry's minutes, keeping where it came from.
import { describe, expect, it, vi } from "vitest";

type Made = { built: unknown; problems: { line: number; message: string }[]; checks: string[] } | Error;
const core = vi.hoisted(() => ({ made: {} as Record<string, Made>, builds: 0, validated: 0, onValidate: null as null | (() => Promise<unknown>) }));
const BUILT = (name: string, perTool: [string, number][]) => ({
  built: {
    fileName: name,
    gcode: "",
    stock: { width: 100, height: 100, thickness: 18 },
    stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, tools: [], perTool: perTool.map(([toolId, minutes], i) => ({ number: i + 1, toolId, name: toolId, cuttingLength: 1, minutes, profile: { radius: 1, tipRadius: 0, slope: 0, round: 0 } })) },
    before: [],
    warnings: [],
    notes: [],
    narrow: [],
  },
  problems: [],
  checks: [],
});

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string, _project: unknown, _stepId: string, part: string) => {
      if (method !== "previewPart") return Promise.reject(new Error("no core in a test"));
      core.builds++;
      const made = core.made[part];
      return made instanceof Error ? Promise.reject(made) : Promise.resolve(made);
    },
    cancel: () => undefined,
    call: (name: string) => {
      if (name === "validateTool") {
        core.validated++;
        // What happens elsewhere between the command's reading and its write.
        const elsewhere = core.onValidate;
        core.onValidate = null;
        return elsewhere ? elsewhere().then(() => null) : Promise.resolve(null);
      }
      if (name === "libraryToFile") return Promise.resolve("");
      return Promise.reject(new Error("no core in a test"));
    },
  },
}));

import type { CutResult, Design, Project, Step, Tool } from "../core/types";
import { DEFAULT_SETUP, defaultInlay, today } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const PLAIN = { rpm: 12000, feed: 1000, plunge: 300, stepover: 1.2, stepdown: 1 };
const mill = { id: "m", name: "Ø6×18 2F", kind: "flat_end", diameter: 6, shankDiameter: 6, fluteLength: 18, flutes: 2, cutting: [{ material: "hardwood", ...PLAIN }] } as Tool;
const vbit = { id: "v", name: "60° V", kind: "v_bit", diameter: 12, shankDiameter: 6, tipAngle: 60, tipDiameter: 0.1, flutes: 2, cutting: [{ material: "hardwood", rpm: 15000, feed: 800, plunge: 200, stepover: 0.5, stepdown: 1 }] } as Tool;
const design: Design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: [[5, 5], [35, 5], [35, 25], [5, 25]], holes: [] }] };

/** A project "Chessboard" with a V-carve inlay "Rose" of hardwood into hardwood, cleared by `m` and carved by `v`, and its glue-up. */
function app(rose: Partial<Step> = {}, tools: Tool[] = [mill, vbit]) {
  core.made = { pocket: BUILT("Rose - pocket.nc", [["m", 4.04], ["v", 6]]), plug: BUILT("Rose - plug.nc", [["v", 5.5]]) };
  core.builds = 0;
  const step = { id: "rose", name: "Rose", material: "hardwood", regionIds: [0], setup: DEFAULT_SETUP, task: { ...defaultInlay("vcarve"), clearingToolIds: ["m"], vbitToolId: "v" }, ...rose } as Step;
  const glue = { id: "glue", name: "Glue in Rose", material: "hardwood", regionIds: [], task: { type: "glue", inlayId: "rose" } } as Step;
  const project = { ...initial.project, name: "Chessboard", design, base: { ...initial.project.base, thickness: 18, material: "hardwood" }, steps: [step, glue] } as Project;
  let state: AppState = { ...initial, ready: true, tools: [], project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  // The project carries its copies of the tools its steps use, as the store keeps them.
  state = reducer(state, { type: "setTools", tools });
  return host;
}
const logOf = (host: { now(): AppState }, id: string) => host.now().tools.find((t) => t.id === id)?.cutting[0].log ?? [];
async function refused(host: Host, name: string, input: Record<string, unknown>): Promise<string | null> {
  try {
    await runCommand(name, input, host);
    return null;
  } catch (e) {
    return (e as Error).message;
  }
}
const run = async (host: Host, input: Record<string, unknown>) => (await runCommand("step_log_run", input, host)) as Record<string, any>;

describe("step_log_run", () => {
  it("makes the step's files when there are none, and logs each row that ran once, its minutes summed over both files", async () => {
    const host = app();
    const answer = await run(host, { id: "rose", outcome: "ok", text: " Clean edges. ", date: "2026-12-05" });
    expect(core.builds).toBe(2);
    const run1 = { project: "Chessboard", step: "Rose" };
    expect(logOf(host, "m")).toEqual([{ date: "2026-12-05", outcome: "ok", at: PLAIN, minutes: 4, run: { ...run1, files: ["Rose - pocket.nc"] }, text: "Clean edges." }]);
    expect(logOf(host, "v")).toEqual([{ date: "2026-12-05", outcome: "ok", at: vbit.cutting[0] && { rpm: 15000, feed: 800, plunge: 200, stepover: 0.5, stepdown: 1 }, minutes: 11.5, run: { ...run1, files: ["Rose - pocket.nc", "Rose - plug.nc"] }, text: "Clean edges." }]);
    expect(answer.step).toEqual({ id: "rose", name: "Rose" });
    expect(answer.files).toEqual(["Rose - pocket.nc", "Rose - plug.nc"]);
    expect(answer.logged.map((l: any) => [l.toolId, l.tool, l.row, l.entry, l.minutes, l.simulatedMinutes])).toEqual([
      ["m", "Ø6×18 2F", "hardwood", 0, 4, 4.04],
      ["v", "60° V", "hardwood", 0, 11.5, 11.5],
    ]);
    expect(answer.logged[0].stepChanged).toBeUndefined();
    expect(answer.skipped).toBeUndefined();
  });

  it("takes the files shown when they are of the project as it is, logs and all, and makes them again when the step changed", async () => {
    const host = app();
    await run(host, { id: "rose", date: "2026-12-05" });
    expect(core.builds).toBe(2);
    // The log changed the tools the project carries: the files are the same.
    const again = await run(host, { id: "rose", files: ["plug"], date: "2026-12-06" });
    expect(core.builds).toBe(2);
    expect(again.logged.map((l: any) => [l.toolId, l.entry, l.minutes])).toEqual([["v", 1, 5.5]]);
    await host.apply({ type: "updateStep", id: "rose", update: (s) => ({ ...s, name: "Rose 2" }) });
    await run(host, { id: "rose", files: ["plug"], dryRun: true });
    expect(core.builds).toBe(4);
  });

  it("logs a run with no note and no outcome as the run alone, today", async () => {
    const host = app();
    await run(host, { id: "rose", files: ["pocket"] });
    expect(logOf(host, "m")[0]).toEqual({ date: today(), at: PLAIN, minutes: 4, run: { project: "Chessboard", step: "Rose", files: ["Rose - pocket.nc"] }, text: "" });
  });

  it("changes no log with dryRun, and answers the same with the places the entries would take", async () => {
    const host = app();
    const dry = await run(host, { id: "rose", text: "x", date: "2026-12-05", dryRun: true });
    expect(dry.dryRun).toBe(true);
    expect(logOf(host, "m")).toEqual([]);
    const done = await run(host, { id: "rose", text: "x", date: "2026-12-05" });
    expect(dry.logged).toEqual(done.logged);
  });

  /** The stock, step by step, worked out for the project as it is, finding these of the inlay's two files. */
  const list = (host: Host, pocket: unknown[], plug: unknown[] = []) => {
    const found = (problems: unknown[]) => ({ stepId: "rose", problems, errors: [], warnings: [], checks: [] });
    return host.apply({ type: "setTimeline", timeline: { project: host.state().project, result: { steps: [found(pocket)], parts: [found(plug)] }, errors: [] } as never });
  };
  const through = { kind: "rapid", line: 90, message: "A rapid move goes through the stock." };

  it("refuses a file the stock, step by step, says not to run, dry run too, unless only the other part is named", async () => {
    const host = app();
    await list(host, [through]);
    for (const dryRun of [true, false])
      expect(await refused(host, "step_log_run", { id: "rose", dryRun })).toBe(
        "Nothing was logged. Stock, step by step finds problems in Rose - pocket.nc. Do not run this file: 1 rapid move through material. To log a run of the plug alone, name it in files.",
      );
    expect(logOf(host, "v")).toEqual([]);
    expect((await run(host, { id: "rose", files: ["plug"] })).files).toEqual(["Rose - plug.nc"]);
  });

  it("refuses a plug's file by what the list holds for the plug's board", async () => {
    const host = app();
    await list(host, [], [through]);
    expect(await refused(host, "step_log_run", { id: "rose", files: ["plug"] })).toBe(
      "Nothing was logged. Stock, step by step finds problems in Rose - plug.nc. Do not run this file: 1 rapid move through material.",
    );
  });

  it("logs as before where the list is not known for the project as it is", async () => {
    const host = app();
    await list(host, [through], [through]);
    await host.apply({ type: "updateStep", id: "rose", update: (s) => ({ ...s, name: "Rose 2" }) });
    expect((await run(host, { id: "rose" })).files).toEqual(["Rose - pocket.nc", "Rose - plug.nc"]);
  });

  it("says the file's own problems where the list finds no more than those", async () => {
    const host = app();
    core.made.plug = { ...BUILT("Rose - plug.nc", [["v", 5.5]]), problems: [through] };
    await list(host, [], [through]);
    expect(await refused(host, "step_log_run", { id: "rose", files: ["plug"] })).toBe(
      "Nothing was logged. The simulation found a problem in Rose - plug.nc, and a file with problems is not one to run: line 90: A rapid move goes through the stock.",
    );
  });

  it("refuses a part whose simulation found problems, unless only the other part is named", async () => {
    const host = app();
    core.made.plug = { ...BUILT("Rose - plug.nc", [["v", 5.5]]), problems: [{ line: 40, message: "A cut goes below the board." }] };
    const why = await refused(host, "step_log_run", { id: "rose" });
    expect(why).toMatch(/^Nothing was logged\. The simulation found a problem in Rose - plug\.nc, and a file with problems is not one to run: line 40: A cut goes below the board\. To log a run of the pocket alone, name it in files\.$/);
    expect(logOf(host, "m")).toEqual([]);
    const pocket = await run(host, { id: "rose", files: ["pocket"] });
    expect(pocket.files).toEqual(["Rose - pocket.nc"]);
    expect(logOf(host, "v")[0].run?.files).toEqual(["Rose - pocket.nc"]);
  });

  it("refuses a part that could not be made, with why, unless only the other part is named", async () => {
    const host = app();
    core.made.plug = new Error("The plug is too thin to carve.");
    expect(await refused(host, "step_log_run", { id: "rose", files: ["plug"] })).toBe("Nothing was logged. The plug could not be made: The plug is too thin to carve.");
    expect((await run(host, { id: "rose", files: ["pocket"] })).logged).toHaveLength(2);
  });

  it("refuses a step done by hand, a suppressed step and a part the step has not", async () => {
    const host = app();
    expect(await refused(host, "step_log_run", { id: "glue" })).toBe('"Glue in Rose" is done by hand: no tool ran.');
    expect(await refused(host, "step_log_run", { id: "rose", files: ["insert"] })).toBe('"Rose" has no part "insert". Its parts: pocket, plug.');
    await host.apply({ type: "updateStep", id: "rose", update: (s) => ({ ...s, suppressed: true }) });
    expect(await refused(host, "step_log_run", { id: "rose" })).toBe('"Rose" is suppressed: there is no file for it.');
    expect(core.builds).toBe(0);
  });

  it("logs at the numbers the step changed, and says which", async () => {
    const host = app({ cutOverrides: { m: { feed: 800 } } });
    const answer = await run(host, { id: "rose", files: ["pocket"], date: "2026-12-05" });
    expect(answer.logged[0]).toMatchObject({ toolId: "m", stepChanged: ["feed"] });
    expect(logOf(host, "m")[0].at).toEqual({ ...PLAIN, feed: 800 });
    // So it is not the row's result as the row is now.
    expect(answer.logged[1].stepChanged).toBeUndefined();
  });

  it("skips a tool that is only in the project, with why, and logs the others; with none left, refuses", async () => {
    const host = app();
    await host.apply({ type: "setTools", tools: [vbit] });
    const answer = await run(host, { id: "rose", files: ["pocket"] });
    expect(answer.logged.map((l: any) => l.toolId)).toEqual(["v"]);
    expect(answer.skipped).toEqual([{ toolId: "m", tool: "Ø6×18 2F", row: "hardwood", files: ["Rose - pocket.nc"], why: '"Ø6×18 2F" is only in this project, not in the tool list: its log is not here.' }]);
    await host.apply({ type: "setTools", tools: [] });
    const none = await refused(host, "step_log_run", { id: "rose", files: ["pocket"] });
    expect(none).toMatch(/^Nothing was logged: no row of the tool list ran in Rose - pocket\.nc\. "Ø6×18 2F" is only in this project/);
  });

  it("takes the user's minutes for a row in place of the simulated, to a tenth, and refuses a row the run does not log", async () => {
    const host = app();
    const answer = await run(host, { id: "rose", minutes: [{ toolId: "v", row: "hardwood", minutes: 12.34 }] });
    expect(answer.logged[1]).toMatchObject({ toolId: "v", minutes: 12.3, simulatedMinutes: 11.5 });
    expect(logOf(host, "v")[0].minutes).toBe(12.3);
    const why = await refused(host, "step_log_run", { id: "rose", minutes: [{ toolId: "v", row: "walnut", minutes: 1 }] });
    expect(why).toMatch(/minutes names the walnut row of "v", which is not logged in this run\. The rows: m hardwood, v hardwood\./);
    expect(await refused(host, "step_log_run", { id: "rose", minutes: [{ toolId: "v", row: "hardwood", minutes: 0 }] })).toMatch(/must be 0\.1 or more/);
    // Typed minutes are not raised to a tenth: under it they are refused.
    expect(await refused(host, "step_log_run", { id: "rose", minutes: [{ toolId: "v", row: "hardwood", minutes: 0.05 }] })).toMatch(/must be 0\.1 or more/);
    expect(await refused(host, "tool_log_cut", { toolId: "v", row: "hardwood", text: "x", minutes: 0.04 })).toMatch(/must be 0\.1 or more/);
    expect(await refused(host, "step_log_run", { id: "rose", minutes: [{ toolId: "v", row: "hardwood", minutes: 10001 }] })).toMatch(/10000 or less/);
  });
  it("logs the same run twice as two entries, and says so when a save elsewhere kept the list without the second", async () => {
    const host = app();
    await run(host, { id: "rose", files: ["pocket"], date: "2026-12-05" });
    const twice = await run(host, { id: "rose", files: ["pocket"], date: "2026-12-05" });
    expect(twice.logged.map((l: any) => [l.toolId, l.entry])).toEqual([["m", 1], ["v", 1]]);
    expect(logOf(host, "m")).toHaveLength(2);
    // The list a save kept is the one from before: the earlier, identical entry is not taken for the new one.
    const before = host.now().tools;
    host.toolsSaved = async () => {
      await host.apply({ type: "setTools", tools: before });
    };
    expect(await refused(host, "step_log_run", { id: "rose", files: ["pocket"], date: "2026-12-05" })).toMatch(/^The run was not logged/);
  });
});

describe("step_log_run refused at the write", () => {
  it("writes nothing when a tool goes from the list between the reading and the write", async () => {
    const host = app();
    core.onValidate = () => host.apply({ type: "setTools", tools: [vbit] });
    expect(await refused(host, "step_log_run", { id: "rose", date: "2026-12-05" })).toBe('Nothing was logged: "Ø6×18 2F" is no longer in the tool list.');
    expect(logOf(host, "v")).toEqual([]);
  });

  it("writes nothing when a row's minutes over both files come to more than an entry holds", async () => {
    const host = app();
    core.made = { pocket: BUILT("Rose - pocket.nc", [["m", 4], ["v", 6000]]), plug: BUILT("Rose - plug.nc", [["v", 5000]]) };
    expect(await refused(host, "step_log_run", { id: "rose", date: "2026-12-05" })).toBe(
      'Nothing was logged: "60° V" ran 11000 min on its hardwood row in Rose - pocket.nc and Rose - plug.nc, more than the 10000 an entry holds.',
    );
    expect([logOf(host, "m"), logOf(host, "v")]).toEqual([[], []]);
    // The user's minutes for the row are what count.
    const answer = await run(host, { id: "rose", date: "2026-12-05", minutes: [{ toolId: "v", row: "hardwood", minutes: 30 }] });
    expect(answer.logged[1]).toMatchObject({ toolId: "v", minutes: 30 });
  });
});

describe("tool_log_cut on a run's entry", () => {
  it("corrects its minutes, keeping where it came from, and may empty its note", async () => {
    const host = app();
    await run(host, { id: "rose", text: "Fine.", date: "2026-12-05" });
    const was = logOf(host, "v")[0];
    await runCommand("tool_log_cut", { toolId: "v", row: "hardwood", entry: 0, minutes: 9.96, outcome: "ok" }, host);
    expect(logOf(host, "v")[0]).toEqual({ ...was, outcome: "ok", minutes: 10 });
    await runCommand("tool_log_cut", { toolId: "v", row: "hardwood", entry: 0, text: "" }, host);
    expect(logOf(host, "v")[0]).toEqual({ ...was, outcome: "ok", minutes: 10, text: "" });
    await runCommand("tool_log_cut", { toolId: "v", row: "hardwood", entry: 0, minutes: null }, host);
    expect("minutes" in logOf(host, "v")[0]).toBe(false);
    expect(logOf(host, "v")[0].run).toEqual(was.run);
  });

  it("still needs a note on an entry that is not a run, and takes minutes on a new one", async () => {
    const host = app();
    const plain: CutResult = { date: "2026-01-01", at: PLAIN, text: "Fine." };
    await host.apply({ type: "setTools", tools: [{ ...mill, cutting: [{ ...mill.cutting[0], log: [plain] }] }, vbit] });
    expect(await refused(host, "tool_log_cut", { toolId: "m", row: "hardwood", entry: 0, text: "" })).toMatch(/text is needed/);
    await runCommand("tool_log_cut", { toolId: "m", row: "hardwood", text: "Dry: alarm.", minutes: 13.74, date: "2026-02-02" }, host);
    expect(logOf(host, "m")[1]).toEqual({ date: "2026-02-02", at: PLAIN, minutes: 13.7, text: "Dry: alarm." });
    expect(await refused(host, "tool_log_cut", { toolId: "m", row: "hardwood", text: "x", minutes: null })).toMatch(/minutes null is for correcting/);
  });
});
