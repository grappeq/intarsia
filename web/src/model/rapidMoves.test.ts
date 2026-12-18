import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Feature, FlatArea, LevelCut, Project, Ring, ShapeCut, SimProblem, Step } from "../core/types";
import { newProject, newStep } from "../state/model";
import { withEnd } from "./depths";
import { joinedAnd, membersWords, rapidMoves } from "./rapidMoves";
import { withTie } from "./tie";

const rect = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const setup = newProject().setup;
const feature = (extra: Partial<Feature> = {}): Feature => ({ model: 1, key: "k", kind: "area", floor: 7, ...extra });

/** A part 12 mm high on a stock of 18: an outline with two levels, D (key d) at x 10 to 50 and E (key e) at x 60 to 100, and two slots. */
const AREAS: FlatArea[] = [
  { key: "t", outer: rect(0, 0, 120, 100), floor: 6 },
  { key: "d", outer: rect(10, 10, 50, 50), top: 6, floor: 3 },
  { key: "e", outer: rect(60, 10, 100, 50), top: 6, floor: 1 },
];
const design = (): Design => ({
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  regions: [
    { id: 1, outer: rect(0, 60, 30, 70), holes: [], feature: feature({ floor: 4 }) },
    { id: 2, outer: rect(40, 60, 70, 70), holes: [], feature: feature({ floor: 4 }) },
    { id: 13, outer: rect(0, 0, 120, 100), holes: [], feature: feature({ kind: "outline", floor: 0, areas: AREAS }) },
  ],
  layers: [],
});
/** The part alone starts its cut at `own` mm below the top, where the core says it. */
const level = (key: string, letter: string, own: number | null = 0): LevelCut => ({ key, letter, start: 0, depth: 10, through: false, recorded: [0, 10], ...(own !== null ? { part: { start: own, depth: 10, through: false } } : {}) });
const CUTS: ShapeCut[] = [{ shape: 13, start: 0, depth: 10, through: false, levels: [level("d", "D"), level("e", "E")] }];
const CUTS_UNKNOWN: ShapeCut[] = [{ shape: 13, start: 0, depth: 10, through: false, levels: [level("d", "D", null), level("e", "E", null)] }];
const slotCuts = (own: number | null = 0): ShapeCut[] => [1, 2].map((shape) => ({ shape, start: 0, depth: 10, through: false, end: 10, ...(own !== null ? { part: { start: own, depth: 10, through: false } } : {}) }));
const SLOT_CUTS: ShapeCut[] = slotCuts();

const pocket = (ids: number[], tied = true): Step => (tied ? withTie(newStep("pocket", ids, [], setup), {}) : newStep("pocket", ids, [], setup));
const projectOf = (steps: Step[], extra: Partial<Project> = {}): Project => ({ ...newProject(), design: design(), steps, ...extra });

/** A rapid move's problem: where it went deepest, how high the material stood there and how low the bit came. */
const rapid = (line: number, x: number, y: number, stood = -0.4, bit = -1.35): SimProblem => ({
  line,
  message: "A rapid move goes through the stock.",
  kind: "rapid",
  at: { from: [x, y, 5], to: [x, y, bit], tool: 2, x, y, stood, bit },
});
const OTHER: SimProblem = { line: 3, message: "A cut goes below the board.", kind: "bottom" };

describe("the rapid moves of a step, grouped by what they lie over", () => {
  it("name a group by the level a move lies over, with its moves in the file's order and the deepest", () => {
    const step = pocket([13]);
    const problems = [rapid(10, 20, 20), rapid(20, 70, 20, -0.4, -1.35), rapid(30, 30, 30, -0.1, -1.35), OTHER];
    const out = rapidMoves(problems, projectOf([step]), step.id, CUTS);
    expect(out.total).toBe(3);
    expect(out.groups.map((g) => [g.name, g.moves.map((m) => m.n), g.member])).toEqual([
      ["Level D", [1, 3], { shape: 13, key: "d" }],
      ["Level E", [2], { shape: 13, key: "e" }],
    ]);
    expect(out.groups[0].deepest).toBeCloseTo(1.25, 6);
    expect(out.groups[1].deepest).toBeCloseTo(0.95, 6);
    expect(out.summary).toBe("3 rapid moves through material");
    expect(out.over).toBe("over levels D and E");
  });

  it("say the shape's words for a plain shape, and look the point up in the step's own shapes", () => {
    const step = pocket([1, 2]);
    const out = rapidMoves([rapid(10, 10, 65), rapid(20, 50, 65), rapid(30, 15, 66)], projectOf([step]), step.id, SLOT_CUTS);
    expect(out.groups.map((g) => [g.name, g.moves.map((m) => m.n)])).toEqual([
      ["Area 1", [1, 3]],
      ["Area 2", [2]],
    ]);
    expect(out.over).toBe("over areas 1 and 2");
  });

  it("put a move outside every shape of the step, or over a part's level the step does not cut, in a group with no name", () => {
    const step = pocket([13]);
    // x 110 is on the outline's top level, which the step has no cut for; y 80 is inside the outline too.
    const out = rapidMoves([rapid(10, 20, 20), rapid(20, 110, 80), rapid(30, 500, 500)], projectOf([step]), step.id, CUTS);
    expect(out.groups.map((g) => [g.name, g.moves.map((m) => m.n)])).toEqual([
      ["Level D", [1]],
      [null, [2, 3]],
    ]);
    expect(out.over).toBeNull();
  });

  it("put every move of a step not tied to a part in one group with no name, and a move with no place there too", () => {
    const loose = pocket([13], false);
    const out = rapidMoves([rapid(10, 20, 20), rapid(20, 70, 20)], projectOf([loose]), loose.id, null);
    expect(out.groups).toHaveLength(1);
    expect(out.groups[0]).toMatchObject({ name: null, member: null, moves: [{ n: 1 }, { n: 2 }] });
    expect(out.over).toBeNull();
    const step = pocket([13]);
    const bare: SimProblem = { line: 40, message: "A rapid move goes through the stock.", kind: "rapid" };
    const mixed = rapidMoves([rapid(10, 20, 20), bare], projectOf([step]), step.id, CUTS);
    expect(mixed.groups.map((g) => [g.name, g.moves.map((m) => m.n)])).toEqual([
      ["Level D", [1]],
      [null, [2]],
    ]);
    expect(mixed.groups[1].deepest).toBeNull();
    expect(mixed.over).toBeNull();
  });

  it("have no names until the core's cuts have come, since the letters are the core's", () => {
    const step = pocket([13]);
    const out = rapidMoves([rapid(10, 20, 20)], projectOf([step]), step.id, null);
    expect(out.groups.map((g) => g.name)).toEqual([null]);
  });

  it("count only the rapid problems, and make nothing of none", () => {
    const step = pocket([13]);
    expect(rapidMoves([OTHER], projectOf([step]), step.id, CUTS)).toMatchObject({ total: 0, groups: [], over: null, cause: null });
  });

  it("scale the place from mm to the drawing's units", () => {
    const step = pocket([13]);
    const half = { ...design(), scale: 0.5 };
    // 40 mm is 80 units: outside D (10 to 50 units), inside E's x range? E is 60 to 100 units: 80 is in.
    const out = rapidMoves([rapid(10, 40, 20)], projectOf([step], { design: half }), step.id, CUTS);
    expect(out.groups.map((g) => g.name)).toEqual(["Level E"]);
  });
});

describe("the summary", () => {
  it("says one move in the singular and many in the plural", () => {
    const step = pocket([13]);
    expect(rapidMoves([rapid(10, 20, 20)], projectOf([step]), step.id, CUTS).summary).toBe("1 rapid move through material");
    expect(rapidMoves([rapid(10, 20, 20), rapid(11, 20, 21)], projectOf([step]), step.id, CUTS).summary).toBe("2 rapid moves through material");
  });

  it("names what the moves lie over in words", () => {
    expect(joinedAnd(["D"])).toBe("D");
    expect(joinedAnd(["D", "E"])).toBe("D and E");
    expect(joinedAnd(["A", "B", "C"])).toBe("A, B and C");
    const step = pocket([13]);
    expect(rapidMoves([rapid(10, 20, 20)], projectOf([step]), step.id, CUTS).over).toBe("over level D");
    expect(membersWords([])).toBe("");
  });
});

describe("the cause", () => {
  const typed = (from: number, shape = 13, key = "d") => withEnd(pocket([13]), { shape, key }, "start", from);

  it("is a From typed for a level, where the material stands higher than it there", () => {
    const step = typed(1.35);
    // Material at 0.4 mm below the top, the From 1.35 mm below it.
    const out = rapidMoves([rapid(10, 20, 20, -0.4, -1.35)], projectOf([step]), step.id, CUTS);
    expect(out.cause).toEqual({ text: "From 1.35 mm is typed for level D. Material stands higher there.", go: { shape: 13, key: "d" } });
  });

  it("names every level that has a From typed, with the number where they agree and without it where they do not", () => {
    const both = withEnd(typed(1.35), { shape: 13, key: "e" }, "start", 1.35);
    const moves = [rapid(10, 20, 20), rapid(20, 70, 20)];
    expect(rapidMoves(moves, projectOf([both]), both.id, CUTS).cause?.text).toBe("From 1.35 mm is typed for levels D and E. Material stands higher there.");
    const apart = withEnd(typed(1.35), { shape: 13, key: "e" }, "start", 2);
    expect(rapidMoves(moves, projectOf([apart]), apart.id, CUTS).cause?.text).toBe("From is typed for levels D and E. Material stands higher there.");
  });

  it("is a From typed for a plain shape", () => {
    const step = withEnd(pocket([1, 2]), { shape: 1 }, "start", 2);
    const out = rapidMoves([rapid(10, 10, 65, -1, -2)], projectOf([step]), step.id, SLOT_CUTS);
    expect(out.cause).toEqual({ text: "From 2 mm is typed for area 1. Material stands higher there.", go: { shape: 1 } });
  });

  it("is none where the material does not stand higher than the From, or no From is typed", () => {
    const step = typed(1.35);
    // The material stood at 1.35 below the top, as low as the From: nothing stands higher.
    expect(rapidMoves([rapid(10, 20, 20, -1.35, -2)], projectOf([step]), step.id, CUTS).cause).toBeNull();
    // 0.01 mm higher is within the tolerance.
    expect(rapidMoves([rapid(10, 20, 20, -1.34, -2)], projectOf([step]), step.id, CUTS).cause).toBeNull();
    const none = pocket([13]);
    expect(rapidMoves([rapid(10, 20, 20)], projectOf([none]), none.id, CUTS).cause).toBeNull();
  });

  it("is none where one move is over a level with no From typed, or over nothing, or has no place", () => {
    const step = typed(1.35);
    expect(rapidMoves([rapid(10, 20, 20), rapid(20, 70, 20)], projectOf([step]), step.id, CUTS).cause).toBeNull();
    expect(rapidMoves([rapid(10, 20, 20), rapid(20, 500, 500)], projectOf([step]), step.id, CUTS).cause).toBeNull();
    expect(rapidMoves([rapid(10, 20, 20), { line: 5, message: "x", kind: "rapid" }], projectOf([step]), step.id, CUTS).cause).toBeNull();
  });

  it("is a part that stands lower than the stock, said as a fact, where the material stood at the board's top", () => {
    const step = pocket([1, 2]);
    // The part 1 is 12 mm high on a stock of 18 mm: 6 mm below its top.
    const project = projectOf([step], { design: { ...design(), models: [{ id: 1, size: [10, 10, 12] }] } as unknown as Design });
    const out = rapidMoves([rapid(10, 10, 65, 0, -3), rapid(20, 50, 65, 0, -3)], project, step.id, SLOT_CUTS);
    expect(out.cause).toEqual({
      text: "The part's top is 6 mm below the stock's top and nothing cuts that material first.",
      advice: "Add a Facing before this operation, or make the stock 12 mm thick.",
    });
  });

  it("is not the low part where some move's material stood lower than the board's top, or a facing comes first", () => {
    const step = pocket([1, 2]);
    const project = projectOf([step], { design: { ...design(), models: [{ id: 1, size: [10, 10, 12] }] } as unknown as Design });
    expect(rapidMoves([rapid(10, 10, 65, 0, -3), rapid(20, 50, 65, -2, -3)], project, step.id, SLOT_CUTS).cause).toBeNull();
    const facing = { ...newStep("facing", [], [], setup), task: { type: "facing", depth: 6 } } as unknown as Step;
    const faced = projectOf([facing, step], { design: { ...design(), models: [{ id: 1, size: [10, 10, 12] }] } as unknown as Design });
    expect(rapidMoves([rapid(10, 10, 65, 0, -3)], faced, step.id, SLOT_CUTS).cause).toBeNull();
  });

  it("is none for a step not tied, whatever the material", () => {
    const loose = pocket([13], false);
    expect(rapidMoves([rapid(10, 20, 20, 0, -3)], projectOf([loose]), loose.id, null).cause).toBeNull();
  });

  it("is the From where the bit came no deeper than it and deeper than where the part alone starts: the browser's case", () => {
    // From 8, the rapid stops a clearance above the start: the bit at 7 mm below the top, the material at the top, the part's own start 0.
    const step = typed(8);
    const out = rapidMoves([rapid(10, 20, 20, 0, -7)], projectOf([step]), step.id, CUTS);
    expect(out.cause?.text).toBe("From 8 mm is typed for level D. Material stands higher there.");
  });

  it("is none where the bit came deeper than the From", () => {
    const step = typed(1.35);
    expect(rapidMoves([rapid(10, 20, 20, -0.4, -1.4)], projectOf([step]), step.id, CUTS).cause).toBeNull();
    expect(rapidMoves([rapid(10, 20, 20, -0.4, -1.36)], projectOf([step]), step.id, CUTS).cause).not.toBeNull();
  });

  it("is none where the bit did not come below where the part alone starts, or that start is not known", () => {
    const step = typed(8);
    // The part alone starts 3 mm down; the bit stopped at 2: the part's own cut would have been above it too.
    const own3 = [{ shape: 13, start: 0, depth: 10, through: false, levels: [level("d", "D", 3), level("e", "E", 3)] }] as ShapeCut[];
    expect(rapidMoves([rapid(10, 20, 20, 0, -2)], projectOf([step]), step.id, own3).cause).toBeNull();
    expect(rapidMoves([rapid(10, 20, 20, 0, -4)], projectOf([step]), step.id, own3).cause).not.toBeNull();
    expect(rapidMoves([rapid(10, 20, 20, 0, -7)], projectOf([step]), step.id, CUTS_UNKNOWN).cause).toBeNull();
    const slot = withEnd(pocket([1, 2]), { shape: 1 }, "start", 8);
    expect(rapidMoves([rapid(10, 10, 65, 0, -7)], projectOf([slot]), slot.id, slotCuts(null)).cause).toBeNull();
    expect(rapidMoves([rapid(10, 10, 65, 0, -7)], projectOf([slot]), slot.id, slotCuts(0)).cause).not.toBeNull();
  });

  it("is none where one of two moves fails a condition, and where a From is typed for one of two levels", () => {
    const both = withEnd(typed(8), { shape: 13, key: "e" }, "start", 8);
    expect(rapidMoves([rapid(10, 20, 20, 0, -7), rapid(20, 70, 20, 0, -9)], projectOf([both]), both.id, CUTS).cause).toBeNull();
    // From typed for D only, a move over each: no cause, and not the low part either.
    const one = typed(8);
    const withParts = { ...design(), models: [{ id: 1, size: [10, 10, 12] }] } as unknown as Design;
    expect(rapidMoves([rapid(10, 20, 20, 0, -7), rapid(20, 70, 20, 0, -7)], projectOf([one], { design: withParts }), one.id, CUTS).cause).toBeNull();
  });
});

describe("the cause of a part that stands lower", () => {
  /** Part 1 is 12 mm high on 18 (6 below the top) and part 2 is as high as the stock; area 1 is of part 1, area 2 of part 2. */
  const twoParts = (): Design =>
    ({
      ...design(),
      regions: [
        { id: 1, outer: rect(0, 60, 30, 70), holes: [], feature: feature({ model: 1, floor: 4 }) },
        { id: 2, outer: rect(40, 60, 70, 70), holes: [], feature: feature({ model: 2, floor: 4 }) },
      ],
      models: [
        { id: 1, size: [10, 10, 12] },
        { id: 2, size: [10, 10, 18] },
      ],
    }) as unknown as Design;
  const step = pocket([1, 2]);
  const project = (d: Design = twoParts(), s: Step = step) => projectOf([s], { design: d });
  const SAYS = "The part's top is 6 mm below the stock's top and nothing cuts that material first.";

  it("is named where every move lies over the low part, at the board's top, with the bit no deeper than the part's top", () => {
    expect(rapidMoves([rapid(10, 10, 65, 0, -3), rapid(20, 20, 65, 0, -6)], project(), step.id, SLOT_CUTS).cause?.text).toBe(SAYS);
  });

  it("is none for a move over another part that stands at the stock's top", () => {
    expect(rapidMoves([rapid(10, 10, 65, 0, -3), rapid(20, 50, 65, 0, -3)], project(), step.id, SLOT_CUTS).cause).toBeNull();
    expect(rapidMoves([rapid(10, 50, 65, 0, -3)], project(), step.id, SLOT_CUTS).cause).toBeNull();
  });

  it("is none for a move over nothing of the step, where another part of the step is low", () => {
    expect(rapidMoves([rapid(10, 10, 65, 0, -3), rapid(20, 500, 500, 0, -3)], project(), step.id, SLOT_CUTS).cause).toBeNull();
  });

  it("is none where the bit came deeper than the part's top", () => {
    expect(rapidMoves([rapid(10, 10, 65, 0, -7)], project(), step.id, SLOT_CUTS).cause).toBeNull();
  });

  it("is none where the material stood lower than the board's top, or a From is typed for any member", () => {
    expect(rapidMoves([rapid(10, 10, 65, -1, -3)], project(), step.id, SLOT_CUTS).cause).toBeNull();
    const typedOne = withEnd(step, { shape: 1 }, "start", 8);
    expect(rapidMoves([rapid(10, 10, 65, 0, -3)], project(twoParts(), typedOne), typedOne.id, SLOT_CUTS).cause?.text ?? "").not.toBe(SAYS);
    // A From typed for a shape no move lies over is no reason against.
    const typedOther = withEnd(step, { shape: 2 }, "start", 8);
    expect(rapidMoves([rapid(10, 10, 65, 0, -3)], project(twoParts(), typedOther), typedOther.id, SLOT_CUTS).cause?.text).toBe(SAYS);
  });
});

describe("a mirrored drawing", () => {
  // A model's shapes are drawn as the stock has them: the core refuses a tied step in a drawing that is mirrored or scaled, and the
  // page works a mirror into the regions on opening. So the move's x is looked up as it is, with no turn of the drawing's width.
  it("finds a move over a level at the place the stock has it, with mirror set", () => {
    const step = pocket([13]);
    const mirrored = { ...design(), mirror: true };
    const out = rapidMoves([rapid(10, 20, 20), rapid(20, 70, 20), rapid(30, 200 - 20, 20)], projectOf([step], { design: mirrored }), step.id, CUTS);
    expect(out.groups.map((g) => [g.name, g.moves.map((m) => m.n)])).toEqual([
      ["Level D", [1]],
      ["Level E", [2]],
      [null, [3]],
    ]);
  });
});

describe("a floor kept as pieces", () => {
  // The floor C of a part split at its necks: the floor's piece and three notches, each a level of its own keyed `{floor}/p@x,y`.
  const FLOOR = "area@60,30,6";
  const piece = (x: number, y: number) => `${FLOOR}/p@${x},${y}`;
  const PIECES: FlatArea[] = [
    { key: "t", outer: rect(0, 0, 120, 100), floor: 12 },
    { key: piece(60, 30), outer: rect(10, 20, 110, 40), top: 12, floor: 6 },
    { key: piece(20, 43), outer: rect(18, 40, 22, 46), top: 12, floor: 6 },
    { key: piece(50, 43), outer: rect(48, 40, 52, 46), top: 12, floor: 6 },
    { key: piece(80, 17), outer: rect(78, 14, 82, 20), top: 12, floor: 6 },
  ];
  const pieces = (): Design => ({ ...design(), regions: [{ id: 13, outer: rect(0, 0, 120, 100), holes: [], feature: feature({ kind: "outline", floor: 0, areas: PIECES }) }] });
  const cuts: ShapeCut[] = [
    {
      shape: 13,
      start: 0,
      depth: 6,
      through: false,
      levels: [level(piece(60, 30), "C"), level(piece(20, 43), "C1"), level(piece(50, 43), "C2"), level(piece(80, 17), "C3")].map((l) => ({ ...l, depth: 6, recorded: [0, 6] as [number, number] })),
    },
  ];

  it("names a move over a notch by its piece, C3, and one over the floor by the floor's piece, C", () => {
    const step = pocket([13]);
    const out = rapidMoves([rapid(10, 80, 16), rapid(20, 60, 30), rapid(30, 81, 18)], projectOf([step], { design: pieces() }), step.id, cuts);
    expect(out.groups.map((g) => [g.name, g.label, g.member, g.moves.map((m) => m.n)])).toEqual([
      ["Level C", "C", { shape: 13, key: piece(60, 30) }, [2]],
      ["Level C3", "C3", { shape: 13, key: piece(80, 17) }, [1, 3]],
    ]);
    expect(out.over).toBe("over levels C and C3");
  });
});
