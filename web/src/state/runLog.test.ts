// The rows a run of a step's files is logged with, and the tool list with the run logged: pure, from made-up files.
import { describe, expect, it } from "vitest";
import type { CutResult, Part, Project, Step, Tool } from "../core/types";
import { DEFAULT_SETUP, atRowNumbers, currentResult, defaultInlay } from "./model";
import { cutOutToolId, cutValues, entryLine, entryMinutes, runFiles, runGroups, sameButLogs, sameEntry, withChange, withRun, type RunSource } from "./runLog";

const PLAIN = { rpm: 12000, feed: 1000, plunge: 300, stepover: 1.2, stepdown: 1 };
const CLEARING = { rpm: 12000, feed: 1500, plunge: 300, stepover: 2.4, stepdown: 2 };
const mill: Tool = {
  id: "m",
  name: "Ø6×18 2F",
  kind: "flat_end",
  diameter: 6,
  shankDiameter: 6,
  fluteLength: 18,
  coating: "DLC",
  cutting: [
    { material: "hardwood", ...PLAIN },
    { material: "hardwood", profile: "clearing", ...CLEARING },
    { material: "walnut", ...PLAIN, feed: 900 },
  ],
} as Tool;
const vbit: Tool = { id: "v", name: "60° V", kind: "v_bit", diameter: 12, shankDiameter: 6, tipAngle: 60, cutting: [{ material: "hardwood", rpm: 15000, feed: 800, plunge: 200, stepover: 0.5, stepdown: 1 }, { material: "walnut", rpm: 15000, feed: 700, plunge: 200, stepover: 0.5, stepdown: 1 }] } as Tool;

/** A V-carve inlay of walnut into hardwood, cleared by `m` and carved by `v`. */
function inlay(change: Partial<Step> = {}, task: object = {}): Step {
  return { id: "rose", name: "Rose", material: "walnut", regionIds: [0], setup: DEFAULT_SETUP, task: { ...defaultInlay("vcarve"), clearingToolIds: ["m"], vbitToolId: "v", ...task }, ...change } as Step;
}
const projectOf = (step: Step, tools: Tool[] = [mill, vbit]): Project => ({ id: "p", name: "Chessboard", design: null, steps: [step], tools, base: { thickness: 18, material: "hardwood" }, machine: {} as Project["machine"], setup: DEFAULT_SETUP }) as Project;
const perTool = (entries: [string, number][]) => entries.map(([toolId, minutes], i) => ({ number: i + 1, toolId, name: toolId, cuttingLength: 1, minutes, profile: { radius: 1, tipRadius: 0, slope: 0, round: 0 } }));
const file = (name: string, tools: [string, number][], problems: { line: number; message: string }[] = []) => ({ built: { fileName: name, stats: { perTool: perTool(tools) } }, problems }) as unknown as RunSource["parts"]["pocket"];
function made(step: Step, parts: Partial<Record<Part, ReturnType<typeof file>>>, errors: string[] = [], tools?: Tool[]): RunSource {
  return { stepId: step.id, project: projectOf(step, tools), parts, errors };
}

describe("the rows that ran in a step's files", () => {
  it("gives each tool of each file its row for what the file cuts, its minutes summed, at the row's numbers", () => {
    const step = inlay();
    const files = runFiles(step, made(step, { pocket: file("Rose - pocket.nc", [["m", 4], ["v", 6], ["m", 1.5]]), plug: file("Rose - plug.nc", [["m", 3], ["v", 5]]) }), [mill, vbit]);
    expect(files.map((f) => [f.name, f.file, f.refused])).toEqual([
      ["pocket", "Rose - pocket.nc", null],
      ["plug", "Rose - plug.nc", null],
    ]);
    expect(files[0].rows.map((r) => [r.toolId, r.tool, r.row, r.minutes, r.changed])).toEqual([
      ["m", "Ø6×18 2F DLC", "hardwood", 5.5, []],
      ["v", "60° V", "hardwood", 6, []],
    ]);
    // The plug is in the inlay's own wood.
    expect(files[1].rows.map((r) => [r.toolId, r.row, r.at.feed])).toEqual([
      ["m", "walnut", 900],
      ["v", "walnut", 700],
    ]);
  });

  it("takes the profile the step names and the numbers it changes, which it says by name", () => {
    const step = inlay({ rowProfiles: { m: "clearing" }, cutOverrides: { m: { feed: 1200, stepover: 2 } } });
    const [pocket] = runFiles(step, made(step, { pocket: file("p.nc", [["m", 4]]) }), [mill, vbit]);
    expect(pocket.rows[0]).toMatchObject({ row: "hardwood@clearing", at: { ...CLEARING, feed: 1200, stepover: 2 }, changed: ["feed", "stepover"] });
  });

  it("gives a row the tool list lacks, and a tool only the project carries, with why, and logs neither", () => {
    const step = inlay();
    const bare = { ...vbit, cutting: vbit.cutting.slice(0, 1) };
    const files = runFiles(step, made(step, { pocket: file("p.nc", [["m", 4], ["v", 2]]), plug: file("q.nc", [["m", 1], ["v", 1]]) }), [bare]);
    const { logged, skipped } = runGroups(files);
    expect(logged.map((g) => [g.toolId, g.row])).toEqual([["v", "hardwood"]]);
    expect(skipped.map((g) => [g.toolId, g.row, g.files, g.why])).toEqual([
      ["m", "hardwood", ["p.nc"], '"Ø6×18 2F DLC" is only in this project, not in the tool list: its log is not here.'],
      ["m", "walnut", ["q.nc"], '"Ø6×18 2F DLC" is only in this project, not in the tool list: its log is not here.'],
      ["v", "walnut", ["q.nc"], '"60° V" in the tool list has no walnut row.'],
    ]);
  });

  it("refuses a part that was not made, and one whose simulation found problems", () => {
    const step = inlay();
    const files = runFiles(step, made(step, { pocket: file("p.nc", [["m", 4]], [{ line: 12, message: "A rapid move goes through the stock." }]) }, ["The plug cannot be carved."]), [mill, vbit]);
    expect(files[0].refused).toBe("The simulation found a problem in p.nc, and a file with problems is not one to run: line 12: A rapid move goes through the stock.");
    expect(files[1]).toMatchObject({ file: null, refused: "The plug could not be made: The plug cannot be carved.", rows: [] });
  });

  it("names a flat inlay's second part its insert, and an operation's one part after what it does", () => {
    const flat = { ...inlay({}, {}), task: { ...defaultInlay("flat"), clearingToolIds: ["m"] } } as Step;
    expect(runFiles(flat, made(flat, {}, []), [mill]).map((f) => f.name)).toEqual(["pocket", "insert"]);
    const pocket = { ...inlay(), material: "hardwood", task: { ...defaultInlay("pocket"), clearingToolIds: ["m"] } } as Step;
    expect(runFiles(pocket, made(pocket, { pocket: file("x.nc", [["m", 2]]) }), [mill]).map((f) => [f.name, f.rows.length])).toEqual([["pocket", 1]]);
  });

  it("gives a facing that trims a glued-in plug the plug's wood, as the core cuts it, and one that does not the stock's", () => {
    const rose = inlay();
    const face = { id: "f", name: "Face", material: "hardwood", regionIds: [0], setup: DEFAULT_SETUP, task: { ...defaultInlay("facing"), above: 1, toolId: "m" } } as Step;
    const project = { ...projectOf(rose), steps: [rose, face] };
    const source = (step: Step): RunSource => ({ stepId: step.id, project: { ...project, steps: [rose, step] }, parts: { pocket: file("Face.nc", [["m", 2]]) }, errors: [] });
    expect(runFiles(face, source(face), [mill]).map((f) => [f.name, f.rows.map((r) => [r.toolId, r.row, r.at.feed])])).toEqual([["facing", [["m", "walnut", 900]]]]);
    const level = { ...face, task: { ...face.task, above: 0 } } as Step;
    expect(runFiles(level, source(level), [mill])[0].rows.map((r) => r.row)).toEqual(["hardwood"]);
  });
});

describe("the end mill that cuts a plug out", () => {
  it("is the one chosen, else the widest of the inlay's end mills that reaches through", () => {
    const narrow = { ...mill, id: "n", diameter: 3 } as Tool;
    const short = { ...mill, id: "s", diameter: 8, fluteLength: 5 } as Tool;
    const step = inlay({}, { cutOut: true, clearingToolIds: ["n", "s", "m"] });
    expect(cutOutToolId(step, projectOf(step, [mill, narrow, short, vbit]))).toBe("m");
    expect(cutOutToolId({ ...step, cutOutToolId: "n" }, projectOf(step))).toBe("n");
    expect(cutOutToolId(inlay(), projectOf(inlay()))).toBeUndefined();
  });

  it("runs its plain row as it is: with a profile or the step's numbers for its clearing, that is a second row, whose minutes are counted with the first", () => {
    const step = inlay({ rowProfiles: { m: "clearing" } }, { cutOut: true });
    const mixed = { ...mill, cutting: [...mill.cutting, { material: "walnut", profile: "clearing", ...CLEARING }] } as Tool;
    const [, plug] = runFiles(step, made(step, { plug: file("q.nc", [["m", 7]]) }, [], [mixed, vbit]), [mixed, vbit]);
    expect(plug.rows.map((r) => [r.row, r.minutes, r.cutOut])).toEqual([
      ["walnut@clearing", 7, false],
      ["walnut", null, true],
    ]);
    // Without a profile or changes, it is one row that also cuts the plug out.
    const plain = inlay({}, { cutOut: true });
    const [, one] = runFiles(plain, made(plain, { plug: file("q.nc", [["m", 7]]) }), [mill, vbit]);
    expect(one.rows.map((r) => [r.row, r.minutes, r.cutOut])).toEqual([["walnut", 7, true]]);
    // Chosen for the cut-out alone, it has all its minutes on its plain row.
    const other = { ...mill, id: "o" } as Tool;
    const alone = inlay({ cutOutToolId: "o", cutOverrides: { o: { feed: 1 } } }, { cutOut: true });
    const [, own] = runFiles(alone, made(alone, { plug: file("q.nc", [["m", 4], ["o", 2]]) }, [], [mill, vbit, other]), [mill, vbit, other]);
    expect(own.rows.map((r) => [r.toolId, r.row, r.minutes, r.cutOut, r.at.feed])).toEqual([
      ["m", "walnut", 4, false, 900],
      ["o", "walnut", 2, true, 900],
    ]);
  });
});

describe("a run logged", () => {
  const step = inlay();
  const both = runFiles(step, made(step, { pocket: file("Rose - pocket.nc", [["m", 4.04], ["v", 6]]), plug: file("Rose - plug.nc", [["v", 5.5]]) }), [mill, vbit]);
  // The plug and the pocket in one wood: the V-bit's one row ran in both files.
  const sameWood = { ...step, material: "hardwood" };
  const oneWood = runFiles(sameWood, made(sameWood, { pocket: file("Rose - pocket.nc", [["m", 4.04], ["v", 6]]), plug: file("Rose - plug.nc", [["v", 5.5]]) }), [mill, vbit]);
  const said = { project: "Chessboard", step: "Rose", date: "2026-12-05", outcome: "ok" as const, text: " Clean edges. " };

  it("is one entry for a row that ran in both files of an inlay, its minutes summed and both files named", () => {
    const { logged } = runGroups(oneWood);
    expect(logged.map((g) => [g.toolId, g.row, g.minutes, g.files])).toEqual([
      ["m", "hardwood", 4.04, ["Rose - pocket.nc"]],
      ["v", "hardwood", 11.5, ["Rose - pocket.nc", "Rose - plug.nc"]],
    ]);
    // In two woods they are two rows.
    expect(runGroups(both).logged.map((g) => g.row)).toEqual(["hardwood", "hardwood", "walnut"]);
  });

  it("adds an entry at the end of each row's log, at the numbers it cut at, with its minutes to a tenth and where it came from", () => {
    const { logged } = runGroups(oneWood);
    const earlier: CutResult = { date: "2026-01-01", outcome: "ok", at: PLAIN, text: "Fine." };
    const tools = [{ ...mill, cutting: mill.cutting.map((c, i) => (i === 0 ? { ...c, log: [earlier] } : c)) }, vbit] as Tool[];
    const { tools: out, entries } = withRun(tools, logged, said);
    expect(out[0].cutting[0].log).toEqual([
      earlier,
      { date: "2026-12-05", outcome: "ok", at: PLAIN, minutes: 4, run: { project: "Chessboard", step: "Rose", files: ["Rose - pocket.nc"] }, text: "Clean edges." },
    ]);
    expect(out[1].cutting[0].log?.[0]).toMatchObject({ minutes: 11.5, run: { files: ["Rose - pocket.nc", "Rose - plug.nc"] } });
    expect(entries.map((e) => [e.group.toolId, e.place])).toEqual([
      ["m", 1],
      ["v", 0],
    ]);
    // Rows and tools that did not run are left as they were.
    expect(out[0].cutting[1]).toBe(tools[0].cutting[1]);
    expect(withRun([...tools, vbit].slice(0, 1), [], said).tools[0]).toBe(tools[0]);
  });

  it("takes minutes the user gave in place of the simulated, and leaves out an outcome not given and the minutes a row has none of", () => {
    const { logged } = runGroups(oneWood);
    const { entries } = withRun([mill, vbit], logged, { ...said, outcome: undefined, text: "", minutes: [{ toolId: "v", row: "hardwood", minutes: 9.96 }] });
    expect(entries[1].entry).toEqual({ date: "2026-12-05", at: vbit.cutting[0] && { rpm: 15000, feed: 800, plunge: 200, stepover: 0.5, stepdown: 1 }, minutes: 10, run: { project: "Chessboard", step: "Rose", files: ["Rose - pocket.nc", "Rose - plug.nc"] }, text: "" });
    const noTime = withRun([mill], [{ ...logged[0], minutes: null }], said).entries[0].entry;
    expect("minutes" in noTime).toBe(false);
  });

  it("keeps minutes to a tenth, and never under one", () => {
    expect([entryMinutes(11.54), entryMinutes(11.55), entryMinutes(0.01), entryMinutes(3)]).toEqual([11.5, 11.6, 0.1, 3]);
  });
});

describe("the numbers a step changes, worked in", () => {
  it("are the row's with the step's in their place, a stepover given in mm", () => {
    expect(withChange({ ...PLAIN, stepoverUnit: "percent" }, { stepover: 2 })).toEqual({ ...PLAIN, stepover: 2 });
    expect(withChange({ ...PLAIN, stepoverUnit: "percent", passes: 2 }, { rpm: 10000 })).toEqual({ ...PLAIN, rpm: 10000, stepoverUnit: "percent", passes: 2 });
    expect(withChange(PLAIN, undefined)).toEqual(PLAIN);
  });
});

describe("files made before a run is logged", () => {
  it("are those of a project that differs only in its tools' logs", () => {
    const p = projectOf(inlay());
    const logged = { ...p, tools: [{ ...mill, cutting: mill.cutting.map((c) => ({ ...c, log: [{ date: "2026-01-01", text: "x" }] })) }, vbit] };
    expect(sameButLogs(p, logged)).toBe(true);
    expect(sameButLogs(p, { ...p, tools: [{ ...mill, cutting: [{ ...mill.cutting[0], feed: 1 }] }, vbit] })).toBe(false);
    expect(sameButLogs(p, { ...p, name: "Other" })).toBe(false);
    // Only the tools are looked into: the same steps made anew are taken for a change, and a key one has and the other has not.
    expect(sameButLogs(p, { ...logged, steps: JSON.parse(JSON.stringify(p.steps)) })).toBe(false);
    expect(sameButLogs(p, { ...p, outputFolder: "x" } as Project)).toBe(false);
  });
});

describe("a log entry in one line", () => {
  const run = { project: "Chessboard", step: "Rose", files: ["Rose - pocket.nc"] };
  it("gives a run's minutes and where it came from, step then project, before the note", () => {
    expect(entryLine({ minutes: 11.5, run, text: "Clean edges." })).toBe("11.5 min · Rose, Chessboard · Clean edges.");
    expect(entryLine({ minutes: 3, run, text: "" })).toBe("3 min · Rose, Chessboard");
    expect(entryLine({ run, text: "Clean." })).toBe("Rose, Chessboard · Clean.");
    expect(entryLine({ text: "Chatter." })).toBe("Chatter.");
  });

  it("is told one entry from another whatever the order of their keys", () => {
    const a: CutResult = { date: "2026-12-05", at: { rpm: 1, feed: 2, plunge: 3, stepover: 4, stepoverUnit: "percent", stepdown: 5 }, minutes: 2, run, text: "" };
    const b = JSON.parse('{"at":{"feed":2,"plunge":3,"rpm":1,"stepdown":5,"stepover":4,"stepoverUnit":"percent"},"date":"2026-12-05","minutes":2,"run":{"files":["Rose - pocket.nc"],"project":"Chessboard","step":"Rose"},"text":""}');
    expect(sameEntry(a, b)).toBe(true);
    expect(sameEntry(a, { ...b, minutes: 3 })).toBe(false);
  });
});

describe("the result that counts for a row", () => {
  it("is not a run logged without an outcome, which must not hide a failure", () => {
    const row = { material: "hardwood", ...PLAIN };
    const failed: CutResult = { date: "2026-03-02", outcome: "failed", at: PLAIN, text: "Burnt." };
    const ran: CutResult = { date: "2026-03-05", at: PLAIN, minutes: 11.5, run: { project: "Chessboard", step: "Rose", files: ["p.nc"] }, text: "" };
    expect(currentResult({ ...row, log: [failed, ran] })).toBe(failed);
    // With an outcome it counts, as any entry does; a note without one that is not a run counts as before.
    const ok: CutResult = { ...ran, outcome: "ok" };
    expect(currentResult({ ...row, log: [failed, ok] })).toBe(ok);
    const note: CutResult = { date: "2026-03-05", at: PLAIN, text: "Looked fine." };
    expect(currentResult({ ...row, log: [failed, note] })).toBe(note);
  });

  it("is told at the row's numbers whatever the order of their keys, as the core writes them or a run's entry does", () => {
    const row = { material: "hardwood", ...PLAIN, stepoverUnit: "percent" as const };
    const read = JSON.parse('{"rpm":12000,"feed":1000,"plunge":300,"stepover":1.2,"stepoverUnit":"percent","stepdown":1}');
    expect(JSON.stringify(cutValues(row))).toBe(JSON.stringify(read));
    expect(atRowNumbers(row, { stepdown: 1, stepoverUnit: "percent", stepover: 1.2, plunge: 300, feed: 1000, rpm: 12000 })).toBe(true);
    expect(atRowNumbers(row, { ...read, feed: 900 })).toBe(false);
    expect(atRowNumbers(row, undefined)).toBe(false);
  });

  it("counts a run with no outcome at the row's numbers in the log, as the sheet greys none of it, though it is not the result", () => {
    const row = { material: "hardwood", ...PLAIN, stepoverUnit: "percent" as const };
    const ran: CutResult = { date: "2026-03-05", at: cutValues(row), minutes: 11.5, run: { project: "Chessboard", step: "Rose", files: ["p.nc"] }, text: "" };
    expect(atRowNumbers(row, ran.at)).toBe(true);
    expect(currentResult({ ...row, log: [ran] })).toBeUndefined();
    expect(atRowNumbers({ ...row, feed: 900 }, ran.at)).toBe(false);
  });
});
