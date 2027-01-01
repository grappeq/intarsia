import { describe, expect, it } from "vitest";
import type { BarThreadFacts, BarThreadStep, DrawnThread, GrooveList, Peg, Project } from "../core/types";
import { defaultInlay, missingFor, stepSummary } from "../state/model";
import { cardTip } from "./cardTips";
import { cardGroups } from "./cardGroups";
import { drawnFacts, drawnThreadOf, factLines, factsKey, heldPeg, pickedPeg, pickRows, threadForPeg, threadLines, typedThreadEnd, withThreadEnd } from "./barThread";
import { grooveLines } from "./grooves";
import { newTurningStep, stretchForPart, turnedModel } from "./turningNew";
import { addedByButton } from "./turningPanel";

const groove = (at: number, from: number, to: number): GrooveList["grooves"][number] => ({ at: [at, 0, 0], from, to, length: 10, width: 1, depth: 0.6, alike: 0 });
const THREAD: DrawnThread = { at: [80, 0, 0], grooves: [1, 2], from: 76, to: 88, lead: 2, pitch: 1, starts: 2, hand: "right", root: 4.77, crest: 5.9, name: "M6×1" };
const LIST: GrooveList = { grooves: [groove(10, 8, 68), groove(80, 76, 88), groove(81, 76, 88)], of: [], cannot: [], threads: [THREAD] };
const M6 = { standard: "metricCoarse", name: "M6×1", diameter: 6, pitch: 1 } as const;
const FINE = { standard: "metricFine", name: "M6×0.75", diameter: 6, pitch: 0.75 } as const;
const PEG: Peg = { from: 76, to: 88, across: 6, threads: [M6, FINE] };
const task = (more: Partial<BarThreadStep> = {}): BarThreadStep => ({ ...(defaultInlay("bar_thread") as BarThreadStep), model: 1, ...more });

describe("the lines of a thread between two shoulders", () => {
  it("names each end, so that no two lines are one", () => {
    const facts: BarThreadFacts = { numbers: null, peg: { from: 8, to: 20, across: 5.96 }, v: { root: 4.7, down: [9, 19], whole: [10, 18] }, passes: 2, depths: 3, why: [], warnings: [] };
    const labels = (radiusAt: (x: number) => number) => factLines(facts, radiusAt).map((line) => line.label).slice(1);
    expect(labels((x) => (x < 8 || x > 20 ? 5 : 2.98))).toEqual(["Without thread at From", "Without thread at To"]);
    expect(labels((x) => (x > 20 ? 5 : 2.98))).toEqual(["Without thread at From", "Without thread at the shoulder"]);
  });
});

describe("the threads and pegs to choose from", () => {
  it("finds the drawn thread by a point of any of its grooves, and none that is gone", () => {
    expect(drawnThreadOf(LIST, [81, 0, 0])).toBe(0);
    expect(drawnThreadOf(LIST, [80, 0, 0])).toBe(0);
    expect(drawnThreadOf(LIST, [10, 0, 0])).toBe(-1);
    expect(drawnThreadOf(LIST, [500, 0, 0])).toBe(-1);
    expect(drawnThreadOf(LIST, undefined)).toBe(-1);
  });

  it("holds the peg a stretch lies on, and no peg for a drawn thread", () => {
    expect(heldPeg(task({ from: 78, to: 88 }), [PEG])).toBe(0);
    expect(heldPeg(task({ from: 70, to: 88 }), [PEG])).toBe(-1);
    expect(heldPeg(task({ from: 78, to: 88, drawn: [80, 0, 0] }), [PEG])).toBe(-1);
    expect(heldPeg(task(), [PEG])).toBe(-1);
  });

  it("fills From, To and the nearest thread of the table the size is from", () => {
    expect(pickedPeg(PEG, task({ diameter: 6, pitch: 0.75 }))).toEqual({ drawn: undefined, from: 76, to: 88, diameter: 6, pitch: 0.75 });
    expect(pickedPeg(PEG, task({ diameter: 6.3, pitch: 0.9 }))).toMatchObject({ diameter: 6, pitch: 1 });
    expect(threadForPeg({ threads: [FINE] }, task({ diameter: 6, pitch: 1 }))).toEqual(FINE);
    // A peg thicker than every table keeps what is typed.
    expect(pickedPeg({ ...PEG, threads: [] }, task())).toEqual({ drawn: undefined, from: 76, to: 88 });
  });

  it("lists the drawn threads, the pegs, and the way back to numbers where a thread is drawn", () => {
    const rows = pickRows(task({ drawn: [81, 0, 0] }), LIST, [PEG]);
    expect(rows.map((r) => [r.title, r.detail, r.on])).toEqual([
      ["The thread on the part", "M6×1, right hand, 2 starts, 76 to 88 mm", true],
      ["Peg 6 mm across", "76 to 88 mm, M6×1", false],
      ["Another, by its numbers", "from the table or typed", false],
    ]);
    expect(rows[2].change).toEqual({ drawn: undefined });
    expect(pickRows(task(), { ...LIST, threads: [] }, [PEG]).map((r) => r.title)).toEqual(["Peg 6 mm across"]);
    expect(pickRows(task(), null, [])).toEqual([]);
    // A drawn thread that is gone leaves the way back to one by its numbers.
    expect(pickRows(task({ drawn: [81, 0, 0] }), { ...LIST, threads: [] }, []).map((r) => [r.key, r.on])).toEqual([["numbers", false]]);
  });

  it("shows a drawn thread's numbers", () => {
    expect(drawnFacts(THREAD).map((f) => f.value)).toEqual(["M6×1", "1 mm", "Right", "2", "5.9 mm", "4.77 mm"]);
    expect(drawnFacts({ ...THREAD, name: null })[0].value).toBe("Not in the tables");
  });
});

describe("the ends of the stretch", () => {
  it("says both ends of a dragged one, within the part and apart", () => {
    expect(withThreadEnd({}, "from", 76.123, 88)).toEqual({ from: 76.12, to: 88 });
    expect(withThreadEnd({ from: 76, to: 88 }, "to", 500, 88)).toEqual({ from: 76, to: 88 });
    expect(withThreadEnd({ from: 76, to: 88 }, "from", 100, 88)).toEqual({ from: 87.9, to: 88 });
  });

  it("refuses a typed end out of range or past the other", () => {
    expect(typedThreadEnd({ to: 88 }, "from", 76)).toEqual({ from: 76, to: 88 });
    expect(typedThreadEnd({ from: 76, to: 88 }, "from", 90)).toBe(false);
    expect(typedThreadEnd({}, "from", -1)).toBe(false);
    expect(typedThreadEnd({ from: 76, to: 88 }, "to", undefined)).toEqual({ from: 76, to: undefined });
  });
});

describe("what the facts say", () => {
  const facts: BarThreadFacts = { numbers: null, peg: { from: 76, to: 88, across: 6 }, v: { root: 4.7, down: [76, 87], whole: [76, 86.4] }, passes: 2, depths: 4, why: [], warnings: [] };

  it("says the passes and how much at a shoulder has no thread", () => {
    expect(factLines(facts, (place) => (place < 76 ? 5 : 0))).toEqual([
      { label: "Passes in each groove", value: "2, in 4 depths" },
      { label: "Without thread at To", value: "up to 1.6 mm" },
    ]);
    expect(factLines(facts, () => 5)[1]).toEqual({ label: "Without thread at the shoulder", value: "up to 1.6 mm" });
  });

  it("says nothing that is not known", () => {
    expect(factLines({ ...facts, passes: null, v: null }, null)).toEqual([]);
    expect(factLines({ ...facts, depths: null }, null)[0].value).toBe("2");
  });

  it("asks anew for a change of the step or a step above, and not for one below", () => {
    const project = (thinner: number, above: number, below: number) =>
      ({ id: "p", base: {}, machine: { axis: {} }, tools: [], design: { models: [] }, steps: [{ id: "a", task: { type: "lathe", allowance: above } }, { id: "t", task: task({ thinner }) }, { id: "b", task: { type: "lathe", allowance: below } }] }) as unknown as Project;
    expect(factsKey(project(0, 1, 1), "t")).toBe(factsKey(project(0, 1, 2), "t"));
    expect(factsKey(project(0, 1, 1), "t")).not.toBe(factsKey(project(0.1, 1, 1), "t"));
    expect(factsKey(project(0, 1, 1), "t")).not.toBe(factsKey(project(0, 2, 1), "t"));
  });
});

describe("the lines of a part's card for drawn threads", () => {
  const project = (...tasks: object[]) => ({ id: "p", design: { models: [{ id: 1 }] }, steps: tasks.map((t, i) => ({ id: `s${i}`, task: t })) }) as unknown as Project;
  const grooves = (picked: number[]) => ({ type: "grooves", model: 1, picked: picked.map((x) => [x, 0, 0]) });
  const say = (p: Project) => threadLines(p, 1, LIST, null).map((l) => l.text);

  it("says a drawn thread no step cuts, only where such a step is in the list", () => {
    expect(say(project())).toEqual([]);
    expect(say(project(task({ from: 76, to: 88 })))).toEqual(["M6×1 thread, 76 to 88 mm: no step cuts it"]);
    expect(say(project(grooves([10])))).toEqual(["M6×1 thread, 76 to 88 mm: no step cuts it"]);
  });

  it("is gone where a thread step or grooves of all its starts cut it, unless suppressed", () => {
    expect(say(project(task({ drawn: [81, 0, 0] })))).toEqual([]);
    expect(say(project(grooves([80, 81])))).toEqual([]);
    expect(say(project(grooves([80])))).toHaveLength(1);
    const off = project(task({ drawn: [80, 0, 0] }));
    off.steps[0].suppressed = true;
    expect(say(off)).toHaveLength(1);
  });

  it("does not tell a drawn thread's grooves a second time", () => {
    expect(grooveLines(project(grooves([10])), 1, LIST, null)).toEqual([]);
    expect(grooveLines(project(grooves([])), 1, LIST, null).map((l) => l.text)).toEqual(["1 groove, 8 to 68 mm: no step cuts it"]);
  });

  it("has a row of its own kind on the card, with a tip", () => {
    const lines = threadLines(project(grooves([10])), 1, LIST, null);
    const groups = cardGroups({ card: { state: "nothing" } as never, marks: [], sits: [], unread: "", writing: false, grooves: lines, unreached: null, where: [] });
    const row = groups.look.find((r) => r.help === "bar-thread")!;
    expect(cardTip(row, { axis: true })!.title).toBe("Nothing cuts this thread yet");
  });
});

describe("the step", () => {
  const bar = (tools: object[] = []) =>
    ({ project: { base: { held: "axis" }, machine: { axis: {} }, steps: [], design: { regions: [], models: [{ id: 1, name: "peg" }] } } as unknown as Project, tools: tools as never });

  it("is added with the only V cutter sharp enough, and no peg picked", () => {
    const { project, tools } = bar([
      { id: "v60", kind: "v_bit", tipAngle: 60 },
      { id: "v90", kind: "v_bit", tipAngle: 90 },
    ]);
    const made = addedByButton("bar_thread", project, {} as never, [], tools);
    expect("step" in made && made.step.name).toContain("Thread on the bar");
    expect("step" in made && made.step.task).toMatchObject({ type: "bar_thread", model: 1, toolId: "v60", fit: "as_bought", starts: 1 });
    expect("step" in made && (made.step.task as BarThreadStep).from).toBeUndefined();
  });

  it("waits for a peg, then for a cutter", () => {
    const step = (more: Partial<BarThreadStep>) => ({ regionIds: [], task: task(more) }) as never;
    expect(missingFor(step({}))).toMatch(/^No peg is picked/);
    expect(missingFor(step({ from: 1, to: 2 }))).toBe("Choose a V cutter first.");
    expect(missingFor(step({ drawn: [1, 2, 3], toolId: "v" }))).toBeNull();
  });

  it("is summed up by its thread", () => {
    const line = (more: Partial<BarThreadStep>) => stepSummary({ regionIds: [], task: task(more) } as never, null);
    expect(line({})).toBe("No peg picked");
    expect(line({ diameter: 6, pitch: 1, from: 76, to: 88 })).toMatch(/M6.*76 to 88 mm/);
    expect(line({ drawn: [1, 2, 3] })).toBe("The thread on the part");
  });

  it("is a turning step, which lets go of a part's picks when given another", () => {
    expect(turnedModel(task())).toBe(1);
    const before = task({ drawn: [1, 2, 3], from: 1, to: 2 });
    expect(stretchForPart(before, { ...before, model: 2 }, { model: 2 })).not.toHaveProperty("drawn");
    expect(stretchForPart(before, { ...before, model: 2 }, { model: 2 })).not.toHaveProperty("from");
    expect("step" in newTurningStep("bar_thread", bar().project, {} as never)).toBe(true);
  });
});
