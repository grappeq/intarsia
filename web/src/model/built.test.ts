// What a step tied to the model cut when it was last generated: what is
// recorded, what the rows, the list and agents say of a change since, and
// which bits of the tool list cut an edge.

import { describe, expect, it } from "vitest";
import type { Design, Feature, Project, ShapeCut, Step, StockTimeline, Tool } from "../core/types";
import { newProject, newStep } from "../state/model";
import { builtFrom, changedCuts, changedMark, changedNotes, changedSinceBuilt, pairWords, recordRenewed, sameCounts, stepsBuiltIn, stepsToAsk, wasGenerated, wasWords, withBuilt, withBuiltPruned } from "./built";
import { cutRow, cutTable } from "./cuts";
import { chosenBit, cutsEdge, edgeFit } from "./edgeBits";

const cut = (extra: Partial<ShapeCut> = {}): ShapeCut => ({ shape: 10, start: 0, depth: 6, through: false, ...extra });
const sq = (id: number) => ({ id, outer: [[0, 0], [1, 0], [1, 1]] as [number, number][], holes: [] });
const drawing = (ids: number[]): Design => ({ sourceName: "", width: 100, height: 100, scale: 1, mirror: false, regions: ids.map(sq) });

function tied(regionIds: number[], built?: Record<string, [number, number]>, id = "p"): Step {
  const blank = newProject("Bracket");
  const step = newStep("pocket", regionIds, [], blank.setup);
  return { ...step, id, task: { ...step.task, fromModel: built ? { built } : {} } } as Step;
}
const fromModel = (step: Step) => (step.task as { fromModel?: { built?: unknown; builtStock?: number } }).fromModel;

describe("what a Generate records of a tied step", () => {
  it("is the core's pair of each cut, for the step's present shapes only, and nothing of a cut with nothing to cut", () => {
    const cuts = [cut({ recorded: [0, 6] }), cut({ shape: 11, start: 6, depth: null, through: true, recorded: [6, 18] }), cut({ shape: 12, nothingToCut: "Shape 12 has nothing to cut.", recorded: null }), cut({ shape: 13, recorded: [1, 2] })];
    // Shape 13 is not the step's: an id given again after a shape was deleted is not spoken for.
    expect(builtFrom({ regionIds: [10, 11, 12] }, cuts)).toEqual({ "10": [0, 6], "11": [6, 18] });
  });

  it("is written into the steps it is for, with the stock's thickness, and leaves the project as it is where nothing changes", () => {
    const project: Project = { ...newProject("Bracket"), design: drawing([10, 11, 99]), steps: [tied([10, 11]), { ...newStep("flat", [1], [], newProject("x").setup), id: "f" }] };
    const once = withBuilt(project, { p: { "10": [0, 6], "11": [6, 18], "99": [0, 1] }, f: { "1": [0, 2] }, gone: { "1": [0, 1] } }, 18);
    expect(once).not.toBe(project);
    expect(fromModel(once.steps[0])).toEqual({ built: { "10": [0, 6], "11": [6, 18] }, builtStock: 18 });
    // Not tied: nothing is written.
    expect(once.steps[1]).toBe(project.steps[1]);
    // The same again: the same project, so that nothing looks changed.
    expect(withBuilt(once, { p: { "11": [6, 18], "10": [0, 6] } }, 18)).toBe(once);
    expect(withBuilt(once, { p: { "10": [0, 6.5], "11": [6, 18] } }, 18)).not.toBe(once);
    // The same cuts in a stock of another thickness are another record.
    expect(fromModel(withBuilt(once, { p: { "10": [0, 6], "11": [6, 18] } }, 20).steps[0])?.builtStock).toBe(20);
  });

  it("leaves out a shape the drawing no longer has", () => {
    const project: Project = { ...newProject("Bracket"), design: drawing([10]), steps: [tied([10, 11])] };
    expect(fromModel(withBuilt(project, { p: { "10": [0, 6], "11": [6, 18] } }, 18).steps[0])?.built).toEqual({ "10": [0, 6] });
  });

  it("is held to the step's shapes and the drawing's wherever a shape leaves either, and the project left as it is where it is", () => {
    const project: Project = { ...newProject("Bracket"), design: drawing([10, 11]), steps: [tied([10, 11], { "10": [0, 6], "11": [6, 18] })] };
    expect(withBuiltPruned(project)).toBe(project);
    // Taken out of the step.
    const out = { ...project, steps: [{ ...project.steps[0], regionIds: [10] }] };
    expect(fromModel(withBuiltPruned(out).steps[0])?.built).toEqual({ "10": [0, 6] });
    // Deleted from the drawing, the step still naming it.
    const gone = { ...project, design: drawing([10]) };
    expect(fromModel(withBuiltPruned(gone).steps[0])?.built).toEqual({ "10": [0, 6] });
  });

  it("is had by a step only once it was generated tied, and only such steps are asked of", () => {
    expect(wasGenerated(tied([10]))).toBe(false);
    expect(wasGenerated(tied([10], { "10": [0, 6] }))).toBe(true);
    expect(wasGenerated({ task: newStep("flat", [1], [], newProject("x").setup).task })).toBe(false);
    expect(stepsToAsk({ steps: [tied([10], undefined, "a"), tied([10], { "10": [0, 6] }, "b"), tied([10], {}, "c")] })).toEqual(["b"]);
    expect(stepsToAsk({ steps: [] })).toEqual([]);
  });

  it("is for the steps the stock step by step made a file of: not one done by hand, left out, refused, or whose file could not be made", () => {
    const step = (stepId: string, extra: Partial<StockTimeline["steps"][number]> = {}) => ({ stepId, byHand: false, file: 0, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array(), ...extra });
    const file = { stepIds: ["a"], built: {} as never, complete: true, errors: [], problems: [] };
    const result = { steps: [step("a"), step("glue", { byHand: true, file: null }), step("off", { suppressed: true, file: null }), step("bad", { errors: ["No V-bit."] }), step("lost", { file: 1 })], files: [file, { ...file, built: null }] };
    expect(stepsBuiltIn(result)).toEqual(["a"]);
  });
});

describe("a cut otherwise than when its step was last generated", () => {
  it("reads in its row with what it was, short, and the sentence in the title", () => {
    expect(wasWords(cut())).toBeNull();
    // Only the end moved: the old end.
    expect(wasWords(cut({ was: [0, 5] }))?.text).toBe("was 0 to 5");
    expect(wasWords(cut({ was: [0, 18], wasThrough: true }))?.text).toBe("was through");
    // The start moved too: the whole of it.
    expect(wasWords(cut({ start: 3, was: [2, 5] }))?.text).toBe("was 2 to 5");
    expect(wasWords(cut({ start: 3, was: [2, 18], wasThrough: true }))?.text).toBe("was 2 mm to through");
    expect(wasWords(cut({ was: [0, 5] }))?.title).toBe("When the step was last generated, this shape was cut 0 to 5 mm below the surface: generate it again for files that cut it as it is now.");
    const row = cutRow(cut({ was: [0, 5] }), undefined, "pocket", 18);
    expect(row).toMatchObject({ text: "0 to 6 mm, was 0 to 5", changed: true });
    // A shape that has nothing to cut now says what it was cut then.
    expect(cutRow(cut({ nothingToCut: "Shape 10 has nothing to cut.", recorded: null, was: [0, 5] }), undefined, "pocket", 18).text).toBe("nothing to cut, was 0 to 5");
  });

  it("takes whether the old cut went through from the core, not from the stock's thickness now", () => {
    // A blind cut of 11.5 mm, the stock made 8 mm thick since: it was not through.
    expect(wasWords(cut({ start: 0, depth: null, through: true, recorded: [0, 8], was: [0, 11.5] }))?.text).toBe("was 0 to 11.5");
    // A cut through, through still in a thicker stock, from where it started: it reads as it did, and says nothing.
    const thicker = cut({ start: 2, depth: null, through: true, recorded: [2, 20], was: [2, 18], wasThrough: true });
    expect(wasWords(thicker)).toBeNull();
    expect(changedCuts([thicker])).toEqual([]);
    expect(cutRow(thicker, undefined, "pocket", 20).text).toBe("2 mm to through");
  });

  it("gives an old number as many decimals as it takes to read otherwise than the new", () => {
    expect(wasWords(cut({ recorded: [0, 6], was: [0, 6.004] }))?.text).toBe("was 0 to 6.004");
    expect(wasWords(cut({ start: 0.003, recorded: [0.003, 6], was: [0, 6] }))?.text).toBe("was 0 to 6");
    expect(wasWords(cut({ start: 1, recorded: [1, 6], was: [1.002, 5] }))?.text).toBe("was 1.002 to 5");
  });

  it("is said of a chamfer by a mark, with its numbers in the title alone, since its row's numbers are its edge's", () => {
    const row = cutRow(cut({ start: 2, depth: 3.5, width: 1.5, recorded: [2, 3.5], was: [3, 4.5] }), undefined, "chamfer", 18);
    expect(row.text).toBe("1.5 wide, 2 mm down, changed");
    expect(row.title).toContain("this shape was cut 3 to 4.5 mm below the surface");
  });

  it("is said in pairs of the rows' words", () => {
    expect(pairWords([0, 18], true)).toBe("through");
    expect(pairWords([2.5, 18], true)).toBe("2.5 mm to through");
    expect(pairWords([2, 5], false)).toBe("2 to 5 mm");
  });

  it("marks its step's line in the list, and nothing where all cut as they did", () => {
    expect(changedMark(0)).toBeNull();
    expect(changedMark(1)).toEqual({ text: "changed", title: "1 shape cuts otherwise than when the step was last generated: generate it again for files that cut it as it is now." });
    expect(changedMark(3)?.title).toMatch(/^3 shapes cut otherwise/);
    expect(changedCuts([cut(), cut({ shape: 11, was: [0, 1] })]).map((c) => c.shape)).toEqual([11]);
  });

  it("sets nothing new for the list where the counts are as they were", () => {
    expect(sameCounts(new Map([["a", 1]]), new Map([["a", 1]]))).toBe(true);
    expect(sameCounts(new Map([["a", 1]]), new Map([["a", 2]]))).toBe(false);
    expect(sameCounts(new Map([["a", 1]]), new Map())).toBe(false);
    expect(sameCounts(new Map(), new Map())).toBe(true);
  });

  it("is told to agents with what it was and what it is, through as the core says it", () => {
    expect(changedSinceBuilt([cut({ recorded: [0, 6] }), cut({ shape: 11, start: 6, depth: null, through: true, recorded: [6, 18], was: [6, 14.5] }), cut({ shape: 12, nothingToCut: "Nothing.", recorded: null, was: [0, 2] }), cut({ shape: 13, recorded: [0, 6], was: [0, 18], wasThrough: true })])).toEqual([
      { shape: 11, was: { from: 6, to: 14.5 }, now: { from: 6, to: "through" } },
      { shape: 12, was: { from: 0, to: 2 }, now: null },
      { shape: 13, was: { from: 0, to: "through" }, now: { from: 0, to: 6 } },
    ]);
  });

  it("is shown with a file where its note is: the core's sentence, and that of a stock of another thickness", () => {
    const notes = ["Pocket 1: Since it was last generated: shape 13 is cut 6 mm deep, was 5.", "The stock is 20 mm thick, was 18.", '"Ø3" runs its Face finish row.'];
    expect(changedNotes(notes)).toEqual(notes.slice(0, 2));
  });
});

const tool = (extra: Partial<Tool>): Tool => ({ id: "t", name: "T", kind: "v_bit", diameter: 12, shankDiameter: 6, cutting: [{ material: "hardwood", rpm: 18000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 }], ...extra });
const V60 = tool({ id: "v60", name: "V 60°", tipAngle: 60 });
const V90 = tool({ id: "v90", name: "V 90°", tipAngle: 90 });
const R2 = tool({ id: "r2", name: "Round r2", kind: "corner_round", cornerRadius: 2 });

describe("the bits of the tool list that cut a part's edge, as the core judges them", () => {
  const bevel = { side: "outside" as const, width: 1.5, angle: 30 };
  const rounding = { side: "outside" as const, width: 2, radius: 2 };

  it("takes a V-bit within half a degree of the bevel's angle off upright, and a corner-rounding bit within 0.05 mm of the radius", () => {
    expect(cutsEdge(V60, bevel)).toBe(true);
    expect(cutsEdge(V60, { ...bevel, angle: 30.5 })).toBe(true);
    expect(cutsEdge(V60, { ...bevel, angle: 30.6 })).toBe(false);
    expect(cutsEdge(V90, bevel)).toBe(false);
    // A V-bit without its angle the core refuses: it cuts no bevel.
    expect(cutsEdge(tool({}), { ...bevel, angle: 45 })).toBe(false);
    expect(cutsEdge(R2, rounding)).toBe(true);
    expect(cutsEdge(R2, { ...rounding, radius: 2.05 })).toBe(true);
    expect(cutsEdge(R2, { ...rounding, radius: 2.1 })).toBe(false);
    expect(cutsEdge(V60, rounding)).toBe(false);
    expect(cutsEdge(R2, bevel)).toBe(false);
  });

  it("says where the list has no bit for an edge, and which bit would where the step's does not cut it", () => {
    expect(edgeFit(bevel, [V90], null, "hardwood")).toEqual({ text: "no V-bit of 60°", title: "The tool list has no bit that cuts this bevel, 30° off upright, which takes a V-bit of 60°: add one, or the step cannot be generated." });
    expect(edgeFit(rounding, [V90], V90, "hardwood")?.text).toBe("no bit of r 2");
    expect(edgeFit(bevel, [V90, V60], V90, "hardwood")).toEqual({ text: 'use "V 60°"', title: 'The step\'s bit, "V 90°", cuts a bevel of 45° off upright, not this bevel, 30° off upright: "V 60°" of the tool list does.' });
    expect(edgeFit(rounding, [V60, R2], V60, "hardwood")?.text).toBe('use "Round r2"');
    // All is well, or nothing is chosen and the list has one: nothing is said.
    expect(edgeFit(bevel, [V60], V60, "hardwood")).toBeNull();
    expect(edgeFit(bevel, [V60], null, "hardwood")).toBeNull();
    expect(edgeFit(undefined, [], null, "hardwood")).toBeNull();
  });

  it("names only a bit with a row for the stock's material, and says where the bits that fit have none", () => {
    const bare = { ...V60, id: "bare", name: "V 60° bare", cutting: [] };
    expect(edgeFit(bevel, [bare, V60], V90, "hardwood")?.text).toBe('use "V 60°"');
    expect(edgeFit(bevel, [bare], V90, "hardwood")).toEqual({ text: "no V-bit of 60° for hardwood", title: '"V 60° bare" of the tool list cuts this bevel, 30° off upright, but has no cutting settings for hardwood: add them in the tool list.' });
    expect(edgeFit(bevel, [V60], V90, "softwood")?.text).toBe("no V-bit of 60° for softwood");
  });

  it("judges the step's bit as the core sees it, the project's copy of it, and one without a tip angle as cutting nothing", () => {
    const listed = { ...V90, id: "v" };
    const copied = { ...V60, id: "v", name: "V (as in the project)" };
    expect(chosenBit("v", { tools: [copied] }, [listed])).toBe(copied);
    expect(chosenBit("v", { tools: [] }, [listed])).toBe(listed);
    expect(chosenBit(null, { tools: [copied] }, [listed])).toBeUndefined();
    const blunt = tool({ id: "x", name: "No angle" });
    expect(edgeFit({ ...bevel, angle: 45 }, [blunt, V90], blunt, "hardwood")).toEqual({ text: 'use "V 90°"', title: 'The step\'s bit, "No angle", cuts nothing the core can tell, having no tip angle, not this bevel, 45° off upright: "V 90°" of the tool list does.' });
  });

  it("is said in a chamfer's rows, and not of a shape with nothing to cut", () => {
    const feature: Feature = { model: 1, key: "edge@1", kind: "edge", floor: 16, top: 18, edge: bevel };
    const fitOf = (f: Feature | undefined) => edgeFit(f?.edge, [V90], V90, "hardwood");
    const regions = [{ id: 10, outer: [], holes: [], feature }, { id: 11, outer: [], holes: [], feature }];
    const design = { sourceName: "", width: 100, height: 100, scale: 1, mirror: false, regions } as never;
    const chamfer = { ...newStep("chamfer", [10, 11], [], newProject("x").setup), id: "c" } as Step;
    const table = cutTable({ ...chamfer, task: { ...chamfer.task, fromModel: {} } as Step["task"] }, design, { cuts: [cut({ width: 1.5, depth: null }), cut({ shape: 11, nothingToCut: "Nothing." })] }, true, 18, fitOf);
    expect(table.rows[0]).toMatchObject({ text: "1.5 mm, V-bit 60°, no V-bit of 60°", unfit: true });
    expect(table.rows[0].title).toContain("The tool list has no bit that cuts this bevel");
    expect(table.rows[1].text).toBe("nothing to cut");
  });
});

describe("a record written again since the files were worked out", () => {
  const project: Project = { ...newProject("Bracket"), design: drawing([10]), steps: [tied([10], { "10": [0, 5] })] };

  it("is seen once a step is generated again, so that the notes of what changed since its last generating are not shown for it", () => {
    const again = withBuilt(project, { p: { "10": [0, 6] } }, 18);
    expect(recordRenewed(project, project, "p")).toBe(false);
    expect(recordRenewed(project, again, "p")).toBe(true);
    // The same record written again is none.
    expect(recordRenewed(again, withBuilt(again, { p: { "10": [0, 6] } }, 18), "p")).toBe(false);
    // A step that is not there, or not tied, has none.
    expect(recordRenewed(project, again, "other")).toBe(false);
  });
});
