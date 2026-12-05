// The page's form to log a run, as plain data: files ticked, minutes typed, what is logged, and the menu's entry.
import { describe, expect, it } from "vitest";
import type { Project, Step } from "../core/types";
import { DEFAULT_SETUP, defaultInlay, newProject } from "./model";
import { entriesSaid, fileMinutes, formRun, formStays, minutesShown, formSaid, logRunItem, minutesTyped, noOutcomeSaid, rowCause, rowId, runSaid, shownMinutes, startForm, type RunForm } from "./runForm";
import { MOST_RUN_MINUTES, runEntry, runGroups, withRun, type RunFile, type RunRow } from "./runLog";

const AT = { rpm: 12000, feed: 1000, plunge: 300, stepover: 1.2, stepdown: 1 };
const V_AT = { rpm: 15000, feed: 800, plunge: 200, stepover: 0.5, stepdown: 1 };
const row = (part: RunRow["part"], file: string, toolId: string, key: string, minutes: number | null, extra: Partial<RunRow> = {}): RunRow => ({
  part,
  file,
  toolId,
  tool: toolId === "m" ? "Ø6×18 2F" : "60° V",
  row: key,
  minutes,
  at: toolId === "m" ? AT : V_AT,
  changed: [],
  cutOut: false,
  ...extra,
});
/** A V-carve inlay's two files: the end mill and the V-bit in the pocket, the V-bit in the plug, on the same row. */
const files = (): RunFile[] => [
  { part: "pocket", name: "pocket", file: "Rose - pocket.nc", refused: null, rows: [row("pocket", "Rose - pocket.nc", "m", "hardwood", 4.04), row("pocket", "Rose - pocket.nc", "v", "hardwood", 6)] },
  { part: "plug", name: "plug", file: "Rose - plug.nc", refused: null, rows: [row("plug", "Rose - plug.nc", "v", "hardwood", 5.5)] },
];
const form = (change: Partial<RunForm> = {}): RunForm => ({ ...startForm("2026-12-05"), ...change });

describe("the form that logs a run", () => {
  it("logs the same row in both files as one entry, its minutes summed, and counts the entries", () => {
    const plan = formRun(files(), form());
    expect(plan.ok).toBe(true);
    expect(plan.logged.map((g) => [g.toolId, g.row, g.files, g.minutes])).toEqual([
      ["m", "hardwood", ["Rose - pocket.nc"], 4.04],
      ["v", "hardwood", ["Rose - pocket.nc", "Rose - plug.nc"], 11.5],
    ]);
    expect(entriesSaid(plan.logged.length)).toBe("2 entries");
    expect(entriesSaid(1)).toBe("1 entry");
    // Each file shows its own minutes, to a tenth, and its total.
    const [pocket, plug] = files();
    expect(pocket.rows.map((r) => shownMinutes(r, form()))).toEqual(["4", "6"]);
    expect(shownMinutes(plug.rows[0], form())).toBe("5.5");
    expect(fileMinutes(pocket)).toBeCloseTo(10.04);
    expect([minutesShown(fileMinutes(pocket)), minutesShown(3.587)]).toEqual(["10", "3.6"]);
  });

  it("takes an unticked file's rows out", () => {
    const plan = formRun(files(), form({ off: ["pocket"] }));
    expect(plan.logged.map((g) => [g.toolId, g.files, g.minutes])).toEqual([["v", ["Rose - plug.nc"], 5.5]]);
    const none = formRun(files(), form({ off: ["pocket", "plug"] }));
    expect([none.ok, none.logged.length]).toEqual([false, 0]);
  });

  it("takes a changed minute in place of the simulated, per file, summed on writing", () => {
    const [pocket] = files();
    const typed = { [rowId(pocket.rows[1])]: "7,5" };
    const plan = formRun(files(), form({ typed }));
    expect(plan.logged[1].minutes).toBe(13);
    expect(shownMinutes(pocket.rows[1], form({ typed }))).toBe("7,5");
    // Written as step_log_run writes it: kept to a tenth.
    const { entries } = withRun([], plan.logged, formSaid(form({ typed, text: " Clean. " }), "Chessboard", "Rose"));
    expect(entries).toEqual([]);
    const tools = [
      { id: "m", cutting: [{ material: "hardwood", ...AT }] },
      { id: "v", cutting: [{ material: "hardwood", ...V_AT }] },
    ] as unknown as Parameters<typeof withRun>[0];
    const written = withRun(tools, plan.logged, formSaid(form({ typed, text: " Clean. ", outcome: "ok" }), "Chessboard", "Rose"));
    expect(written.entries.map((e) => e.entry)).toEqual([
      { date: "2026-12-05", outcome: "ok", at: AT, minutes: 4, run: { project: "Chessboard", step: "Rose", files: ["Rose - pocket.nc"] }, text: "Clean." },
      { date: "2026-12-05", outcome: "ok", at: V_AT, minutes: 13, run: { project: "Chessboard", step: "Rose", files: ["Rose - pocket.nc", "Rose - plug.nc"] }, text: "Clean." },
    ]);
  });

  it("is not to be logged with minutes empty, not above 0, over the limit or not a number, nor without a date", () => {
    const [pocket] = files();
    const id = rowId(pocket.rows[0]);
    for (const bad of ["", " ", "0", "-1", "10000.1", "1e3", "abc", "4..5"]) {
      const plan = formRun(files(), form({ typed: { [id]: bad } }));
      expect([bad, plan.ok, plan.bad]).toEqual([bad, false, [id]]);
    }
    for (const good of ["0.1", "10000", ".5", "12,"]) expect(formRun(files(), form({ typed: { [id]: good } })).ok).toBe(true);
    // A bad minute in an unticked file does not count.
    expect(formRun(files(), form({ typed: { [id]: "" }, off: ["pocket"] })).ok).toBe(true);
    expect(formRun(files(), form({ date: "" })).ok).toBe(false);
    expect([minutesTyped("2,5"), minutesTyped("0"), minutesTyped("Infinity")]).toEqual([2.5, null, null]);
  });

  it("greys a row that cannot be logged, with its short reason, and logs nothing when only such rows are left", () => {
    const only = row("pocket", "p.nc", "m", "hardwood", 4, { why: '"Ø6×18 2F" is only in this project, not in the tool list: its log is not here.', cause: "project only" });
    const lacking = row("pocket", "p.nc", "v", "walnut", 2, { why: '"60° V" in the tool list has no walnut row.', cause: "no row" });
    const file: RunFile = { part: "pocket", name: "pocket", file: "p.nc", refused: null, rows: [only, lacking] };
    expect([rowCause(only), rowCause(lacking), rowCause(files()[0].rows[0])]).toEqual(["not in the tool list: not logged", "no such row in the tool list: not logged", null]);
    expect(shownMinutes(only, form())).toBeNull();
    const plan = formRun([file], form());
    expect([plan.ok, plan.logged.length, plan.skipped.length]).toEqual([false, 0, 2]);
    // Its minutes, never shown in a field, do not stop the others.
    const both = formRun([file, files()[1]], form({ typed: { [rowId(only)]: "" } }));
    expect([both.ok, both.logged.length]).toEqual([true, 1]);
  });

  it("has no field for the cut-out's plain row whose time is counted with its clearing row", () => {
    const counted = row("plug", "q.nc", "m", "walnut", null, { cutOut: true });
    expect(shownMinutes(counted, form())).toBeNull();
    const plan = formRun([{ part: "plug", name: "plug", file: "q.nc", refused: null, rows: [row("plug", "q.nc", "m", "walnut@clearing", 7), counted] }], form());
    expect(plan.logged.map((g) => [g.row, g.minutes])).toEqual([
      ["walnut@clearing", 7],
      ["walnut", null],
    ]);
  });

  it("says what came of it in one line", () => {
    expect(runSaid.logged("Rose", 4)).toBe('Logged the run of "Rose": 4 entries.');
    expect(runSaid.notLogged("Rose", "The simulation found a problem in p.nc, and a file with problems is not one to run: line 3: x")).toBe(
      'The run of "Rose" was not logged. The simulation found a problem in p.nc, and a file with problems is not one to run: line 3: x',
    );
    expect(runSaid.notKept("Rose")).toBe('The run of "Rose" was not logged with every row: the tool list was changed elsewhere at the same moment.');
  });
});

describe("the menu's Log a run…", () => {
  const rose = { id: "rose", name: "Rose", material: "hardwood", regionIds: [0], setup: DEFAULT_SETUP, task: { ...defaultInlay("vcarve"), clearingToolIds: ["m"], vbitToolId: "v" } } as Step;
  const glue = { id: "glue", name: "Glue in Rose", material: "hardwood", regionIds: [], task: { type: "glue", inlayId: "rose" } } as Step;
  it("is where Export is: not for a step done by hand, off while files are made and for a suppressed step", () => {
    expect(logRunItem(rose, [rose, glue], false)).toEqual({ disabled: false });
    expect(logRunItem(rose, [rose, glue], true)).toEqual({ disabled: true });
    const off = { ...rose, suppressed: true };
    expect(logRunItem(off, [off, glue], false)).toEqual({ disabled: true, title: "It is suppressed: there is no file for it." });
  });
});

describe("typed minutes", () => {
  it("are plain numbers from a tenth to the limit: 0.04 is refused, not raised to a tenth", () => {
    for (const t of ["0", "", " ", "abc", "1e3", "-1", "0x10", "1 2", "NaN", "Infinity", "10000.1", "99999", "0.04", "0.09"]) expect(minutesTyped(t), t).toBeNull();
    for (const t of ["0.1", " 3 ", "2,5", ".5", "5.", String(MOST_RUN_MINUTES)]) expect(minutesTyped(t), t).not.toBeNull();
    const [pocket] = files();
    const plan = formRun(files(), form({ typed: { [rowId(pocket.rows[0])]: "0.04" } }));
    expect([plan.ok, plan.bad]).toEqual([false, [rowId(pocket.rows[0])]]);
  });

  it("a bad field of an unticked file does not stop the run, and does when ticked again", () => {
    const [pocket] = files();
    const typed = { [rowId(pocket.rows[0])]: "x" };
    expect(formRun(files(), form({ typed, off: ["pocket"] })).ok).toBe(true);
    const on = formRun(files(), form({ typed }));
    expect([on.ok, on.bad.length]).toEqual([false, 1]);
  });

  it("are shown as typed, even empty", () => {
    const [pocket] = files();
    expect(shownMinutes(pocket.rows[0], form({ typed: { [rowId(pocket.rows[0])]: "" } }))).toBe("");
  });
});

describe("minutes summed over two files", () => {
  it("over the limit an entry holds stop the form, both fields marked, though each is within it", () => {
    const typed = Object.fromEntries(files().map((f) => [rowId(f.rows.at(-1)!), String(MOST_RUN_MINUTES)]));
    const plan = formRun(files(), form({ typed }));
    expect(plan.ok).toBe(false);
    expect(plan.bad.sort()).toEqual(files().map((f) => rowId(f.rows.at(-1)!)).sort());
    // Within it, the entry holds the sum.
    const half = Object.fromEntries(files().map((f) => [rowId(f.rows.at(-1)!), String(MOST_RUN_MINUTES / 2)]));
    const within = formRun(files(), form({ typed: half }));
    expect(within.ok).toBe(true);
    expect(runEntry(within.logged[1], { project: "p", step: "s", date: "2026-12-05", text: "" }).minutes).toBe(MOST_RUN_MINUTES);
  });

  it("typed in one file only are added to the other's simulated", () => {
    const [pocket] = files();
    const plan = formRun(files(), form({ typed: { [rowId(pocket.rows[1])]: "2" } }));
    expect(plan.logged.map((g) => [g.toolId, g.minutes])).toEqual([
      ["m", 4.04],
      ["v", 7.5],
    ]);
  });

  it("leave out a row counted with another row", () => {
    const f = files();
    f[1].rows[0] = { ...f[1].rows[0], minutes: null };
    expect(runGroups(f).logged[1].minutes).toBe(6);
  });
});

describe("a ticked file whose rows are all skipped", () => {
  it("adds nothing, and the others are logged; alone, nothing is", () => {
    const only = row("pocket", "p.nc", "m", "hardwood", 4, { why: "x", cause: "project only" });
    const skippedFile: RunFile = { part: "pocket", name: "pocket", file: "p.nc", refused: null, rows: [only] };
    const plan = formRun([skippedFile, files()[1]], form());
    expect([plan.ok, plan.logged.map((g) => g.files), plan.skipped.length]).toEqual([true, [["Rose - plug.nc"]], 1]);
    expect(formRun([skippedFile, files()[1]], form({ off: ["plug"] })).ok).toBe(false);
  });
});

describe("the form as the project changes", () => {
  const rose = { id: "rose", name: "Rose", material: "hardwood", regionIds: [0], setup: DEFAULT_SETUP, task: defaultInlay("vcarve") } as Step;
  const opened: Project = { ...newProject("Chessboard"), steps: [rose], tools: [{ id: "m", name: "Ø6×18 2F", cutting: [{ material: "hardwood", ...AT }] }] as Project["tools"] };
  it("stays with the same project but for its tools' logs, and closes for another project, the step gone or changed", () => {
    expect(formStays(opened, opened, "rose")).toBe(true);
    const logged = { ...opened, tools: opened.tools.map((t) => ({ ...t, cutting: t.cutting.map((c) => ({ ...c, log: [{ date: "2026-12-05", text: "x" }] })) })) };
    expect(formStays(opened, logged, "rose")).toBe(true);
    expect(logged.tools[0].cutting[0].log).toHaveLength(1);
    expect(formStays(opened, { ...opened, tools: [{ ...opened.tools[0], cutting: [{ ...opened.tools[0].cutting[0], feed: 1 }] }] }, "rose")).toBe(false);
    expect(formStays(opened, { ...opened, id: "other" }, "rose")).toBe(false);
    expect(formStays(opened, { ...opened, steps: [] }, "rose")).toBe(false);
    expect(formStays(opened, { ...opened, steps: [{ ...rose, name: "Lily" }] }, "rose")).toBe(false);
  });
});

describe("the lines of a run", () => {
  it("say no outcome as the form does, and know a refusal from other notices", () => {
    expect(noOutcomeSaid({ run: { project: "p", step: "s", files: [] } })).toBe("only the run");
    expect([noOutcomeSaid({}), noOutcomeSaid(undefined)]).toEqual(["only a note", "only a note"]);
    expect(runSaid.isRefusal({ kind: "error", text: runSaid.notLogged("Rose", "x") })).toBe(true);
    expect(runSaid.isRefusal({ kind: "error", text: runSaid.notKept("Rose") })).toBe(true);
    expect(runSaid.isRefusal({ kind: "info", text: runSaid.logged("Rose", 1) })).toBe(false);
    expect(runSaid.isRefusal({ kind: "error", text: "Could not save." })).toBe(false);
  });
});
