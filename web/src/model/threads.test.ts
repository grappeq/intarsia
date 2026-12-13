import { describe, expect, it } from "vitest";
import type { Step, ThreadCircle, ThreadNumbers, ThreadOp, ThreadPass, Tool } from "../core/types";
import { defaultInlay, missingFor, stepSummary, stepToolIds, taskSettingsProblem } from "../state/model";
import {
  STANDARDS,
  holeOf,
  lineNear,
  passRows,
  passesOf,
  sizeFacts,
  tableLines,
  threadAsk,
  threadBottom,
  threadFactLines,
  threadFits,
  threadLength,
  threadLine,
  threadMillFor,
  threadName,
  threadSection,
  threadSummary,
  threadToolProblems,
  threadWarnings,
  usualDrill,
  withHoleCircles,
  partHoles,
  tiedCaption,
  tiedSample,
} from "./threads";
import { canTie, chooseShape, isTied, withShapesChosen } from "./tie";
import { takesDepth } from "./depths";
import type { Design } from "../core/types";

const thread = (rest: Partial<ThreadOp> = {}): ThreadOp => ({ ...(defaultInlay("thread") as ThreadOp), diameter: 4, pitch: 0.7, ...rest });
const step = (task: ThreadOp, holes = 4): Step => ({ id: "s", name: "Thread 1", material: "brass", regionIds: Array.from({ length: holes }, (_, i) => i + 1), task });
const mill = (rest: Partial<Tool> = {}): Tool => ({ id: "t", name: "M4×0.7 Thread Mill 12 reach", kind: "thread_mill", diameter: 3.15, shankDiameter: 3.175, fluteLength: 12, threadDiameter: 4, pitch: 0.7, cutting: [], ...rest }) as Tool;

describe("the line of a thread step in the list", () => {
  it("names the thread, how deep and how many holes", () => {
    expect(stepSummary(step(thread({ depth: 5 })))).toBe("Thread M4×0.7, 5 mm deep, 4 holes");
    expect(stepSummary(step(thread({ diameter: 3, pitch: 0.5, hand: "left" }), 1))).toBe("Thread M3×0.5 left hand, through, 1 hole");
  });

  it("says where the holes start, and names a thread of a unified table as it is called", () => {
    expect(threadSummary(thread({ depth: 6, startDepth: 2 }), 2)).toBe("Thread M4×0.7, 6 mm deep from 2 mm, 2 holes");
    expect(threadSummary(thread({ diameter: 6.35, pitch: 25.4 / 20, depth: null }), 3)).toBe("Thread 1/4-20, through, 3 holes");
  });

  it("names a thread of no table by its width and pitch", () => {
    expect(threadName(4.2, 0.6)).toBe("M4.2×0.6");
    expect(stepSummary(step(thread({ diameter: 42, pitch: 0.75, depth: 8 }), 1))).toBe("Thread M42×0.75, 8 mm deep, 1 hole");
  });
});

describe("the tables", () => {
  it("hold every line once, and find each by its numbers", () => {
    for (const { standard } of STANDARDS) {
      const lines = tableLines(standard);
      expect(lines.length, standard).toBeGreaterThan(5);
      for (const line of lines) {
        expect(threadLine(line.diameter, line.pitch)?.line.name, `${standard} ${line.name}`).toBe(line.name);
      }
    }
  });

  it("find a thread only by both of its numbers", () => {
    expect(threadLine(4, 0.7)).toMatchObject({ standard: "metricCoarse", line: { name: "M4×0.7", drill: 3.3 } });
    expect(threadLine(4, 0.5)).toMatchObject({ standard: "metricFine", line: { name: "M4×0.5" } });
    expect(threadLine(4, 0.6)).toBeNull();
    expect(threadLine(4.0000001, 0.7)?.line.name).toBe("M4×0.7");
  });

  it("give the usual drill of a line, and a typed thread's width less its pitch, to a tenth", () => {
    expect(usualDrill(4, 0.7)).toBe(3.3);
    expect(usualDrill(42, 0.75)).toBe(41.3);
    expect(usualDrill(4.2, 0.6)).toBe(3.6);
    expect(holeOf({ diameter: 4, pitch: 0.7, hole: null })).toBe(3.3);
    expect(holeOf({ diameter: 4, pitch: 0.7, hole: 3.4 })).toBe(3.4);
  });

  it("offer the line nearest a width in another table", () => {
    expect(lineNear("metricCoarse", 4.1)?.name).toBe("M4×0.7");
    expect(lineNear("unc", 6.3)?.name).toBe("1/4-20");
    expect(lineNear("unf", 5)?.name).toBe("#10-32");
  });

  it("limit a typed thread to what the core takes", () => {
    expect(threadFits(4, 0.7)).toBe(true);
    expect(threadFits(0.9, 0.2)).toBe(false);
    expect(threadFits(31, 1)).toBe(false);
    expect(threadFits(4, 2)).toBe(false);
    expect(threadFits(4, 0.1)).toBe(false);
  });
});

const issue = (rest: Record<string, unknown>) => taskSettingsProblem({ ...thread(), ...rest } as { type: string });

describe("a new thread step", () => {
  it("starts as the core's default does, and chooses nothing", () => {
    expect(defaultInlay("thread")).toEqual({ type: "thread", diameter: 3, pitch: 0.5, hand: "right", depth: null, startDepth: 0, hole: null, holesThere: false, passes: null, spring: true, looser: 0, toolId: null });
  });

  it("asks for a thread mill first, and holds its tool", () => {
    expect(missingFor(step(thread()))).toBe("Choose a thread mill first.");
    const chosen = step(thread({ toolId: "t" }));
    expect(missingFor(chosen)).toBeNull();
    expect(stepToolIds(chosen)).toEqual(["t"]);
  });

  it("is held to the core's limits", () => {
    expect(issue({})).toBeNull();
    expect(issue({ diameter: 40 })).toBe("diameter must be a number from 1 to 30.");
    expect(issue({ pitch: 5 })).toBe("pitch must be a number from 0.2 to 4.");
    expect(issue({ diameter: 3, pitch: 1.6 })).toBe("pitch must be less than half the diameter.");
    expect(issue({ looser: 0.6 })).toBe("looser must be a number from -0.2 to 0.5.");
    expect(issue({ passes: 11 })).toBe("passes must be a whole number from 1 to 10, or null.");
    expect(issue({ passes: 2.5 })).toContain("whole number");
    expect(issue({ hole: 0 })).toBe("hole must be a number greater than 0, or null.");
    expect(issue({ depth: 0 })).toBe("depth must be a number greater than 0.");
    expect(issue({ hand: "up" })).toBe('hand must be "right" or "left".');
    expect(issue({ startDepth: -1 })).toBe("startDepth must be a number, 0 or more.");
  });
});

describe("what the core is asked", () => {
  it("is the thread, the hole, the passes and the cutter, with what is not given left out", () => {
    expect(threadAsk(thread({ passes: 3 }), undefined, undefined)).toEqual({ diameter: 4, pitch: 0.7, looser: 0, hole: null, passes: 3, spring: true, cutter: null });
    const ask = threadAsk(thread(), mill({ tipFlat: 0.05 }), { passes: 2, feed: 96 });
    expect(ask.cutter).toEqual({ diameter: 3.15, tipFlat: 0.05, threadDiameter: 4, feed: 96 });
    expect(threadAsk(thread(), mill({ threadDiameter: undefined }), undefined).cutter).toEqual({ diameter: 3.15 });
  });

  it("takes the passes from the step, else the tool's row, else two", () => {
    expect(passesOf({ passes: 4 }, { passes: 3 })).toBe(4);
    expect(passesOf({ passes: null }, { passes: 3 })).toBe(3);
    expect(passesOf({ passes: null }, undefined)).toBe(2);
    expect(passesOf({ passes: null }, { passes: null })).toBe(2);
  });
});

describe("the mill a thread starts with", () => {
  const m3 = mill({ id: "m3", threadDiameter: 3, pitch: 0.5 });
  const m4 = mill({ id: "m4" });
  const other = { id: "e", kind: "flat_end", diameter: 3 } as Tool;
  it("is the one sold for it", () => {
    expect(threadMillFor([other, m3, m4], 4, 0.7)?.id).toBe("m4");
    expect(threadMillFor([other, m3, m4], 3, 0.5)?.id).toBe("m3");
  });
  it("is the only one there is, when none is sold for it, and none when there are several", () => {
    expect(threadMillFor([other, m4], 5, 0.8)?.id).toBe("m4");
    expect(threadMillFor([other, m3, m4], 5, 0.8)).toBeUndefined();
    expect(threadMillFor([other], 4, 0.7)).toBeUndefined();
  });
});

// What the core answers for M4×0.7 and Makera's 3.15 mm bit, with no tip flat given and with one of 0.05 (`threads.rs`).
const circle = (rest: Partial<ThreadCircle> = {}): ThreadCircle => ({ radius: 0.425, before: 0.425, reach: 0, loss: 0.034, takenBack: 0, leftAcross: 0.034, leftAlong: 0.0196, warns: false, ...rest });
const passes: ThreadPass[] = [
  { radius: 0.2874, reach: 1.8624, feed: 67.4, again: false },
  { radius: 0.425, reach: 2, feed: 96, again: false },
  { radius: 0.425, reach: 2, feed: 96, again: true },
];

describe("the table of passes", () => {
  it("has a line to each pass, the last run again named so", () => {
    expect(passRows(passes)).toEqual([
      { pass: "1", out: "Ø3.72", circle: "Ø0.57", feed: "67 mm/min" },
      { pass: "2", out: "Ø4", circle: "Ø0.85", feed: "96 mm/min" },
      { pass: "again", out: "Ø4", circle: "Ø0.85", feed: "96 mm/min" },
    ]);
  });

  it("shows a dash where the tool's row gives no feed", () => {
    expect(passRows([{ ...passes[0], feed: null }])[0].feed).toBe("–");
  });
});

describe("what was done about the cutter's size", () => {
  it("says nothing was taken back where no tip flat is given, and what is left", () => {
    expect(sizeFacts(circle(), false)).toEqual([
      { label: "Taken back for the cutter's size", value: "none: no tip flat given" },
      { label: "Flanks still thinned by", value: "0.034 mm" },
    ]);
  });

  it("says what was taken back, and that nothing is left when it all was", () => {
    expect(sizeFacts(circle({ reach: 0.1, takenBack: 0.034, leftAcross: 0 }), true)).toEqual([
      { label: "Taken back for the cutter's size", value: "0.034 mm" },
      { label: "Flanks still thinned by", value: "nothing" },
    ]);
    expect(sizeFacts(circle({ takenBack: 0 }), true)[0].value).toBe("none");
    expect(sizeFacts(circle({ takenBack: 0.015, leftAcross: 0.018 }), true)[1].value).toBe("0.018 mm");
  });
});

describe("a thread's facts", () => {
  const facts = { name: "M4×0.7", fromTable: true, minor: 3.2424, largest: 3.4224, depth: 0.3788, drill: 3.3, rootFlat: 0.0875 };
  it("read as the bore range, the usual drill and how deep the thread is cut from the hole", () => {
    expect(threadFactLines(facts, 3.3, 4)).toEqual([
      { value: "3.24 to 3.42 mm", label: "Bore" },
      { value: "3.3 mm", label: "Usual drill" },
      { value: "0.35 mm", label: "Thread depth" },
    ]);
  });
  it("give the smallest bore alone where no largest is known", () => {
    expect(threadFactLines({ ...facts, largest: null }, 3.3, 4)[0].value).toBe("3.24 mm");
  });
  it("never cut a depth below nothing from a hole wider than the thread", () => {
    expect(threadFactLines(facts, 4.4, 4)[2].value).toBe("0 mm");
  });
});

describe("a tool that does not fit", () => {
  const task = thread({ depth: 5, toolId: "t" });
  const good = (rest: Partial<Tool> = {}) => threadToolProblems(task, mill(rest), 8, 0.2, null);

  it("fits, for a bit sold for the thread", () => {
    expect(good()).toEqual([]);
  });

  it("is refused for being as wide as the hole", () => {
    expect(good({ diameter: 3.3 })).toEqual([`"M4×0.7 Thread Mill 12 reach" is 3.3 mm across its teeth, and the hole is 3.3 mm: it does not go in.`]);
    expect(threadToolProblems(thread({ diameter: 3, pitch: 0.5, depth: 5, hole: 2.2 }), mill({ diameter: 2.42 }), 8, 0.2, null)).toEqual([
      `"M4×0.7 Thread Mill 12 reach" is 2.42 mm across its teeth, and the hole is 2.2 mm: it does not go in. Drill the hole 2.5 mm.`,
    ]);
  });

  it("is refused when it is no thread mill, as the build refuses it, and sends no cutter to the core", () => {
    const flat = { id: "e", name: "End mill", kind: "flat_end", diameter: 3, cutting: [] } as unknown as Tool;
    expect(threadToolProblems(task, flat, 8, 0.2, null)).toEqual(['"End mill" is not a thread mill: choose a thread mill.']);
    expect(threadAsk(task, flat, undefined).cutter).toBeNull();
  });

  it("is refused for a hole as wide as the thread", () => {
    expect(threadToolProblems(thread({ depth: 5, hole: 4.1 }), mill(), 8, 0.2, null)).toEqual(["The hole is 4.1 mm wide: nothing is left for an M4×0.7 thread."]);
  });

  it("is refused for holes that start below the stock, as the build refuses them", () => {
    expect(threadToolProblems(thread({ depth: 2, startDepth: 9 }), mill(), 8, 0.2, null)).toEqual(["The holes start 9 mm deep, but the stock is 8 mm thick. Start them higher."]);
  });

  it("is refused for a hole as wide as a looser-set thread's circle allows, narrower than the thread", () => {
    expect(threadToolProblems(thread({ depth: 5, hole: 3.85, looser: -0.2 }), mill(), 8, 0.2, null)).toHaveLength(1);
    expect(threadToolProblems(thread({ depth: 5, hole: 3.85 }), mill(), 8, 0.2, null)).toEqual([]);
  });

  it("is refused for reaching less deep than the thread", () => {
    expect(threadToolProblems(thread({ depth: 14 }), mill(), 20, 0.2, null)).toEqual([`The thread goes 14 mm deep, but "M4×0.7 Thread Mill 12 reach" reaches only 12 mm.`]);
    // The shoulder, where the tool gives one, is the reach.
    expect(threadToolProblems(thread({ depth: 11 }), mill({ shoulderLength: 10 }), 20, 0.2, null)).toHaveLength(1);
  });

  it("counts a thread right through as the stock, the cut past it and a pitch", () => {
    expect(threadLength(thread({ depth: null }), 8, 0.2)).toBeCloseTo(8.9, 9);
    expect(threadBottom(thread({ depth: 5, startDepth: 1 }), 8, 0.2)).toBe(6);
    expect(threadToolProblems(thread({ depth: null }), mill({ fluteLength: 8 }), 8, 0.2, null)).toEqual([`The thread goes 8.9 mm deep, but "M4×0.7 Thread Mill 12 reach" reaches only 8 mm.`]);
  });

  it("is refused for a tooth too flat for the pitch, and for more rows of teeth than one", () => {
    expect(good({ tipFlat: 0.1 })).toEqual([`The flat on the teeth of "M4×0.7 Thread Mill 12 reach" is 0.1 mm, too wide for a pitch of 0.7 mm: the finest it cuts is 0.8 mm.`]);
    expect(good({ teethRows: 3 })[0]).toContain("3 rows of teeth");
    expect(good({ tipAngle: 90 })[0]).toContain("60° profile");
  });

  it("is refused where the core says no circle can be run", () => {
    const numbers = { thread: {}, hole: 3.3, cutter: { error: "tooWide" } } as unknown as ThreadNumbers;
    expect(threadToolProblems(task, mill(), 8, 0.2, numbers)).toEqual([`"M4×0.7 Thread Mill 12 reach" is 3.15 mm across its teeth, too wide to go round inside an M4×0.7 thread.`]);
  });
});

describe("what is warned of before a file is made", () => {
  const numbers = (cutter: ThreadNumbers["cutter"], hole = 3.3, largest: number | null = 3.4224): ThreadNumbers => ({
    thread: { name: "M4×0.7", fromTable: true, minor: 3.2424, largest, depth: 0.3788, drill: 3.3, rootFlat: 0.0875 },
    hole,
    cutter,
  });
  it("says nothing for the usual drill", () => {
    expect(threadWarnings(thread(), mill(), numbers(null))).toEqual([]);
  });
  it("says a hole wider than the standard allows leaves a shallow thread", () => {
    expect(threadWarnings(thread({ hole: 3.6 }), mill(), numbers(null, 3.6))).toEqual(["The hole is 3.6 mm wide, and M4×0.7 wants 3.24 to 3.42 mm: the thread comes out about half as deep as it should."]);
  });
  it("knows no limit for a thread the tolerance table lacks", () => {
    expect(threadWarnings(thread({ hole: 3.9 }), mill(), numbers(null, 3.9, null))).toEqual([]);
  });
  it("says the flanks come out thin where the core warns of it", () => {
    const cutter = { circle: circle({ warns: true, leftAcross: 0.05 }), teethFeed: 452, passes };
    expect(threadWarnings(thread(), mill(), numbers(cutter))).toEqual([`"M4×0.7 Thread Mill 12 reach" is 79% of the thread's width: the flanks come out 0.05 mm thin. A looser fit, not a fault.`]);
  });
});

describe("the section through a hole", () => {
  const base = { diameter: 4, pitch: 0.7, hole: 3.3, start: 0, length: 5, thickness: 8, throughCut: 0.2 };

  it("ends the tool where the thread ends, and draws the hole and thread to their radii", () => {
    const s = threadSection(base);
    expect(s.bottom).toBe(5);
    expect(s.through).toBe(false);
    expect([s.holeRadius, s.radius]).toEqual([1.65, 2]);
    expect(s.end).toBe(5);
    expect(s.tool).toBeNull();
    expect(s.floor).toBe(8);
  });

  it("goes past the stock's bottom by the cut and a pitch for a thread right through, over a spoilboard", () => {
    const s = threadSection({ ...base, length: null });
    expect(s.through).toBe(true);
    expect(s.bottom).toBeCloseTo(8.9, 9);
    expect(s.end).toBe(8);
    expect(s.floor).toBeCloseTo(9.3, 9);
  });

  it("cuts a groove in each wall a pitch apart, half a pitch off from one wall to the other, with the flat at the bottom an eighth of the pitch", () => {
    const s = threadSection(base);
    const right = s.grooves.filter((g) => g.side === 1);
    const left = s.grooves.filter((g) => g.side === -1);
    expect(right.length).toBeGreaterThan(5);
    expect(left.length).toBeGreaterThan(5);
    const mid = (g: (typeof right)[number]) => (g.from + g.to) / 2;
    expect(mid(right[1]) - mid(right[0])).toBeCloseTo(-0.7, 9);
    // The groove opens wider at the wall than its flat: the flat is 0.0875, the opening 0.0875 + 2 × 0.35 × tan 30°.
    expect(right[1].to - right[1].from).toBeCloseTo(0.0875, 9);
    expect(right[1].b - right[1].a).toBeCloseTo(0.0875 + 2 * 0.35 * Math.tan(Math.PI / 6), 9);
    expect(Math.abs(mid(left[1]) - mid(right[1]))).toBeCloseTo(0.35, 9);
    // None above where the thread starts, nor below the stock.
    for (const g of s.grooves) {
      expect(g.a).toBeGreaterThanOrEqual(0);
      expect(g.b).toBeLessThanOrEqual(8);
    }
  });

  it("draws no groove where the hole is as wide as the thread", () => {
    expect(threadSection({ ...base, hole: 4 }).grooves).toEqual([]);
  });

  it("puts the cutter on its circle at the bottom, with the ring of teeth ending at its end", () => {
    const s = threadSection({ ...base, tool: { diameter: 3.15, reach: 12, shank: 3.175, neck: 2.2 }, circle: 0.425, reaches: [1.86, 2] });
    const t = s.tool!;
    expect(t.axis).toBe(0.425);
    expect(t.half).toBe(1.575);
    expect(t.neckHalf).toBe(1.1);
    expect(t.teethBottom).toBe(5);
    // A tooth with no flat given is an eighth of the pitch, and its flanks rise at 30° from the neck out.
    expect(t.flat).toBeCloseTo(0.0875, 9);
    expect(t.teethTop).toBeCloseTo(5 - (0.0875 + 2 * 0.475 * Math.tan(Math.PI / 6)), 9);
    expect(t.reachTo).toBe(-7);
    expect(t.short).toBe(false);
    expect(s.passes).toEqual([1.86, 2]);
    expect(s.halfWidth).toBeGreaterThan(2.4);
  });

  it("draws a flat that is given, and marks a thread deeper than the tool reaches", () => {
    const s = threadSection({ ...base, length: 5, tool: { diameter: 3.15, reach: 4, shank: 3.175, tipFlat: 0.05 }, circle: 0.43 });
    expect(s.tool!.flat).toBe(0.05);
    expect(s.tool!.reachTo).toBe(1);
    expect(s.tool!.short).toBe(true);
  });

  it("draws a neck of its own where none is given, as deep under the teeth as the thread is cut", () => {
    const s = threadSection({ ...base, tool: { diameter: 3.15, shank: 3.175 }, circle: 0.43 });
    expect(s.tool!.neckHalf).toBeCloseTo(1.575 - 0.5413 * 0.7, 9);
    expect(s.tool!.reachTo).toBeNull();
    expect(s.tool!.short).toBe(false);
  });
});

describe("the drawing's circles", () => {
  const ring = (cx: number, cy: number, r: number): [number, number][] => Array.from({ length: 40 }, (_, k): [number, number] => [cx + r * Math.cos((k / 40) * 2 * Math.PI), cy + r * Math.sin((k / 40) * 2 * Math.PI)]);

  it("add a circle of the drilled width at the centre of each outer one", () => {
    const rings = [ring(20, 15, 2), ring(40, 15, 2)];
    const out = withHoleCircles(rings, 3.3);
    expect(out).toHaveLength(4);
    expect(out.slice(0, 2)).toEqual(rings);
    for (const [i, cx] of [20, 40].entries()) {
      const c = out[2 + i];
      expect(c.every(([x, y]) => Math.abs(Math.hypot(x - cx, y - 15) - 1.65) < 1e-9)).toBe(true);
    }
  });

  it("leave a drawing with no outlines as it is", () => {
    expect(withHoleCircles([], 3.3)).toEqual([]);
  });
});

describe("a thread tied to the part's holes", () => {
  const ring = (cx: number, r: number): [number, number][] => Array.from({ length: 24 }, (_, k): [number, number] => [cx + r * Math.cos((k / 24) * 2 * Math.PI), 10 + r * Math.sin((k / 24) * 2 * Math.PI)]);
  const holeShape = (id: number, cx: number, d: number) => ({ id, layer: 1, outer: ring(cx, d / 2), holes: [], feature: { model: 1, key: `h${id}`, kind: "hole", floor: 0, hole: { diameter: d, end: "flat" } } });
  const design = { width: 100, height: 60, scale: 1, models: [{ id: 1 }], regions: [holeShape(1, 10, 3.3), holeShape(2, 30, 3.3), holeShape(3, 50, 5), { id: 4, layer: 1, outer: ring(70, 2), holes: [] }] } as unknown as Design;

  it("is a step that can be tied, which a part's holes tie and a drawn shape unties", () => {
    const open = step(thread(), 0);
    expect(canTie(open.task)).toBe(true);
    const tied = chooseShape({ ...open, regionIds: [] }, design, 1);
    expect("step" in tied && isTied(tied.step)).toBe(true);
    const drawn = chooseShape({ ...open, regionIds: [] }, design, 4);
    expect("step" in drawn && isTied(drawn.step)).toBe(false);
    expect("refused" in chooseShape({ ...open, regionIds: [1] }, design, 4)).toBe(true);
    const all = withShapesChosen({ ...open, regionIds: [1, 2] }, design);
    expect("step" in all && isTied(all.step)).toBe(true);
  });

  it("has a line saying its depths come from the part, with the thread and the holes", () => {
    const tied = { ...step({ ...thread(), fromModel: {} }, 4) };
    expect(stepSummary(tied)).toBe("Thread M4×0.7, depths from the part, 4 holes");
    expect(stepSummary({ ...tied, regionIds: [1] , task: { ...thread({ diameter: 3, pitch: 0.5, hand: "left" }), fromModel: {} } })).toBe("Thread M3×0.5, depths from the part, 1 hole");
  });

  it("takes a depth typed for a hole, as a drilling does", () => {
    expect(takesDepth("thread", { kind: "hole" })).toBe(true);
    expect(takesDepth("thread", undefined)).toBe(false);
  });

  it("is drawn for the first hole's width, the others said, and with a sample length", () => {
    expect(partHoles([1, 2, 3, 4], design)).toEqual([3.3, 5]);
    expect(partHoles([4], design)).toEqual([]);
    expect(partHoles([1], null)).toEqual([]);
    expect(tiedSample(thread(), [3.3, 5])).toMatchObject({ hole: 3.3, startDepth: 0, depth: 8 });
    expect(tiedSample(thread(), [])).toMatchObject({ hole: null });
    expect(tiedCaption([3.3])).toBe("Drawn for the first hole, Ø3.3 mm, from the part.");
    expect(tiedCaption([3.3, 5])).toBe("Drawn for the first hole, Ø3.3 mm, from the part. The holes differ: Ø3.3, Ø5 mm.");
    expect(tiedCaption([])).toContain("No hole");
  });
});
