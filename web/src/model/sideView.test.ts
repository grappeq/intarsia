import { describe, expect, it } from "vitest";
import { pointedLevel, pointedWhole, sameTargets, targetOfMembers } from "./levels";
import type { Design, DesignRegion, FlatArea, Ring } from "../core/types";
import {
  markHalf,
  stripSpans,
  stripWide,
  bandLabels,
  depthAtPointer,
  dragBegun,
  grabOffset,
  holdsOf,
  pillShifts,
  LEAST_HEIGHT,
  bandsOf,
  scaleFor,
  chooseLine,
  cutMember,
  draggedTo,
  floorAreas,
  floorsOf,
  insideSpans,
  levelMarks,
  lineFor,
  lineKey,
  nudgedTo,
  reachWords,
  ringsOf,
  snapDepth,
  woodAlong,
  type CutMember,
  type Line,
} from "./sideView";

const rect = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const circle = (cx: number, cy: number, r: number): Ring => Array.from({ length: 32 }, (_, i) => [cx + r * Math.cos((i / 32) * 2 * Math.PI), cy + r * Math.sin((i / 32) * 2 * Math.PI)] as [number, number]);

const THICK = 28;
const STOCK = { width: 60, height: 40 };
/** A line from the left across the stock at the height `y`. */
const across = (y: number): Line => ({ from: [0, y], to: [STOCK.width, y], length: STOCK.width });

const area = (key: string, outer: Ring, floor: number, holes: Ring[] = [], open = false): FlatArea => ({ key, outer, holes, floor, ...(open ? { open } : {}) });

/** A part's outline, number 13, with the levels given. */
function outline(areas: FlatArea[]): DesignRegion {
  return {
    id: 13,
    outer: rect(0, 0, 40, 20),
    holes: [],
    feature: { model: 1, key: "outline", kind: "outline", floor: 0, areas },
  };
}
const designOf = (...regions: DesignRegion[]): Design => ({ sourceName: "t", width: STOCK.width, height: STOCK.height, scale: 1, mirror: false, regions });

// The outer level A is 8 mm deep (floor 20), the inner B and C are 14 mm deep (floor 14), the third E in C 18 mm (floor 10).
const A = area("A", rect(0, 0, 40, 20), 20);
const B = area("B", rect(10, 5, 20, 15), 14);
const C = area("C", rect(25, 5, 35, 15), 14);
const E = area("E", rect(28, 8, 32, 12), 10);
const part = outline([A, B, C, E]);
const design = designOf(part);
const at = (key: string, start: number, end: number, label = key, nothing?: string): CutMember => ({ shape: 13, key, label, start, end, ...(nothing ? { nothing } : {}) });
const through = across(10);
const spans = (list: { t0: number; t1: number }[]) => list.map((s) => [s.t0, s.t1]);

describe("which member the side view cuts through", () => {
  it("is the first of the picked group", () => {
    expect(cutMember([{ shape: 5 }, { shape: 6 }], [{ shape: 1 }])).toEqual({ shape: 5 });
  });
  it("is the first row where nothing is picked", () => {
    expect(cutMember([], [{ shape: 1 }, { shape: 2 }])).toEqual({ shape: 1 });
  });
  it("is none where there is neither", () => {
    expect(cutMember([], [])).toBeNull();
  });
});

describe("where a line is inside an area", () => {
  it("enters and leaves a plain area once", () => {
    expect(spans(insideSpans(through, { outer: rect(5, 0, 25, 20), holes: [] }))).toEqual([[5, 25]]);
  });
  it("leaves a gap at a hole", () => {
    expect(spans(insideSpans(through, { outer: rect(0, 0, 40, 20), holes: [rect(10, 5, 20, 15)] }))).toEqual([[0, 10], [20, 40]]);
  });
  it("leaves a gap at an island in a hole as well as at the hole: the island is in again", () => {
    const rings = { outer: rect(0, 0, 40, 20), holes: [rect(10, 5, 30, 15)] };
    expect(spans(insideSpans(through, rings))).toEqual([[0, 10], [30, 40]]);
  });
  it("is not fooled by a vertex on the line or an edge along it", () => {
    const diamond: Ring = [[10, 10], [20, 0], [30, 10], [20, 20]];
    expect(spans(insideSpans(through, { outer: diamond, holes: [] }))).toEqual([[10, 30]]);
  });
  it("is clipped to the line's length", () => {
    expect(spans(insideSpans({ ...through, to: [30, 10], length: 30 }, { outer: rect(20, 0, 50, 20), holes: [] }))).toEqual([[20, 30]]);
  });
  it("finds nothing where the line is a point", () => {
    expect(insideSpans({ from: [1, 1], to: [1, 1], length: 0 }, { outer: rect(0, 0, 4, 4), holes: [] })).toEqual([]);
  });
});

describe("the strip a contour cuts", () => {
  const round = (spans: { t0: number; t1: number }[]) => spans.map((s) => [s.t0, s.t1].map((v) => Math.round(v * 100) / 100));
  const box = { outer: rect(10, 5, 40, 25), holes: [rect(20, 10, 30, 20)] };

  it("runs outside, inside or on the outlines, those of the holes as well", () => {
    expect(round(stripSpans(across(15), box, "outside", 3))).toEqual([[7, 10], [20, 23], [27, 30], [40, 43]]);
    expect(round(stripSpans(across(15), box, "inside", 3))).toEqual([[10, 13], [17, 20], [30, 33], [37, 40]]);
    expect(round(stripSpans(across(15), box, "on", 3))).toEqual([[8.5, 11.5], [18.5, 21.5], [28.5, 31.5], [38.5, 41.5]]);
  });

  it("is as wide as the line crosses it, where it crosses aslant", () => {
    const slanted = { outer: [[10, 0], [50, 0], [50, 40]] as Ring, holes: [] };
    // The side from (50, 40) to (10, 0) goes up at 45 degrees: 3 mm of strip are 4.24 along the line.
    expect(round(stripSpans(across(20), slanted, "outside", 3))).toEqual([[25.76, 30], [50, 53]]);
  });

  it("is one where two meet, stops at the stock's edge, and is none without a width", () => {
    expect(round(stripSpans(across(15), { outer: rect(1, 5, 59, 25), holes: [rect(20, 10, 24, 20)] }, "outside", 3))).toEqual([[0, 1], [20, 24], [59, 60]]);
    expect(stripSpans(across(15), box, "outside", 0)).toEqual([]);
    expect(stripSpans(across(35), box, "outside", 3)).toEqual([]);
  });

  it("is as wide as an end mill, or as a V-bit is at the top of its cut", () => {
    expect(stripWide({ kind: "flat_end", diameter: 6 }, 28)).toBe(6);
    expect(stripWide({ kind: "v_bit", diameter: 6, tipDiameter: 0.2, tipAngle: 90 }, 1)).toBeCloseTo(2.2);
    expect(stripWide({ kind: "v_bit", diameter: 6, tipAngle: 90 }, 20)).toBe(6);
    expect(stripWide(undefined, 5)).toBeGreaterThan(0);
  });

  it("is what a contour's bands are: round the part's rim alone, on the side each shape is cut on", () => {
    const part: DesignRegion = { ...outline([]), outer: rect(10, 5, 40, 25), holes: [rect(20, 10, 30, 20)] };
    const hole: DesignRegion = { id: 2, outer: rect(20, 10, 30, 20), holes: [], feature: { model: 1, key: "h", kind: "hole", floor: 0 } };
    const members: CutMember[] = [
      { shape: 13, label: "13", start: 0, end: 28.4, cut: { side: "outside" } },
      { shape: 2, label: "2", start: 3, end: 28.4, cut: { side: "inside" } },
    ];
    const bands = bandsOf(across(15), designOf(part, hole), members, [members[0]], THICK, { wide: 3, side: "on" });
    expect(bands.map((b) => [b.member, Math.round(b.t0), Math.round(b.t1), b.from, b.to, b.picked])).toEqual([
      ["13", 7, 10, 0, 28, true],
      ["13", 40, 43, 0, 28, true],
      ["2", 20, 23, 3, 28, false],
      ["2", 27, 30, 3, 28, false],
    ]);
    // A step that clears its shapes cuts all that lies within.
    expect(bandsOf(across(15), designOf(hole), [members[1]], [], THICK)).toHaveLength(1);
  });
});

describe("the line chosen through an area", () => {
  it("runs across the narrow side, through the middle, over the whole stock", () => {
    const wide = chooseLine({ outer: rect(10, 20, 50, 26), holes: [] }, STOCK)!;
    expect(wide.from).toEqual([30, 40]);
    expect(wide.to).toEqual([30, 0]);
    expect(wide.length).toBe(40);
    const tall = chooseLine({ outer: rect(10, 0, 16, 30), holes: [] }, STOCK)!;
    expect(tall.from).toEqual([0, 15]);
    expect(tall.to).toEqual([60, 15]);
    expect(tall.length).toBe(60);
  });
  it("moves off the middle where that lies on an island", () => {
    const rings = { outer: rect(0, 0, 40, 30), holes: [rect(15, 5, 25, 25)] };
    const line = chooseLine(rings, STOCK)!;
    expect(line.from[0]).not.toBeCloseTo(20);
    expect(insideSpans(line, rings).length).toBeGreaterThan(0);
  });
  it("moves off the middle where that lies outside an L", () => {
    const ell: Ring = [[0, 0], [30, 0], [30, 8], [8, 8], [8, 30], [0, 30]];
    const line = chooseLine({ outer: ell, holes: [] }, STOCK)!;
    expect(insideSpans(line, { outer: ell, holes: [] }).reduce((sum, s) => sum + s.t1 - s.t0, 0)).toBeGreaterThan(5);
  });
  it("has none for an area no line passes through", () => {
    expect(chooseLine({ outer: [[0, 0], [1, 1]], holes: [] }, STOCK)).toBeNull();
    expect(chooseLine({ outer: rect(5, 5, 10, 10), holes: [rect(5, 5, 10, 10)] }, STOCK)).toBeNull();
  });
  it("is made for a level of an outline, by its key", () => {
    const line = lineFor(design, { shape: 13, key: "B" }, STOCK, 10)!;
    expect(line.from).toEqual([15, 40]);
    expect(lineFor(design, { shape: 13, key: "nowhere" }, STOCK, 10)).toBeNull();
    expect(lineFor(design, null, STOCK, 10)).toBeNull();
  });
  it("has a key that tells one line from another", () => {
    expect(lineKey(through)).not.toBe(lineKey(across(11)));
    expect(lineKey(null)).toBe("");
  });
});

describe("rings of a member", () => {
  it("are a level's area, or a shape's own", () => {
    expect(ringsOf(design, { shape: 13, key: "C" })!.outer).toBe(C.outer);
    expect(ringsOf(design, { shape: 13 })!.outer).toBe(part.outer);
    expect(ringsOf(design, { shape: 99 })).toBeNull();
  });
});

describe("what the step cuts, one pocket inside another", () => {
  const picked = [{ shape: 13, key: "B" }];
  const band = (list: ReturnType<typeof bandsOf>) => list.map((b) => `${b.label}:${b.t0}-${b.t1}@${b.from}-${b.to}${b.picked ? "*" : ""}`);

  it("case 1: both cleared, the outer from the surface on each side of the inner, the inner from the outer's floor", () => {
    const list = bandsOf(through, design, [at("A", 0, 8), at("B", 8, 14)], picked, THICK);
    expect(band(list)).toEqual(["A:0-40@0-8", "B:10-20@8-14*"]);
  });
  it("case 2: only the inner cleared", () => {
    expect(band(bandsOf(through, design, [at("B", 8, 14)], picked, THICK))).toEqual(["B:10-20@8-14*"]);
  });
  it("case 2: only the outer cleared, and it runs over the inner's place too", () => {
    expect(band(bandsOf(through, design, [at("A", 0, 8)], [], THICK))).toEqual(["A:0-40@0-8"]);
  });
  it("case 3: the outer ends shallower than the part, and the inner starts on what is left standing there", () => {
    const list = bandsOf(through, design, [at("A", 0, 5), at("B", 5, 14)], picked, THICK);
    expect(band(list)).toEqual(["A:0-40@0-5", "B:10-20@5-14*"]);
  });
  it("case 5: an inner that ends above the outer's floor has nothing to cut, and the outer clears over it", () => {
    const list = bandsOf(through, design, [at("A", 0, 8), at("B", 8, 6, "B", "Ends above its start")], [], THICK);
    expect(band(list)).toEqual(["A:0-40@0-8"]);
  });
  it("case 9: three deep, two inner ones, and an island", () => {
    const withIsland = designOf(outline([A, area("B", rect(10, 5, 20, 15), 14, [rect(13, 8, 17, 12)]), C, E]));
    const list = bandsOf(through, withIsland, [at("A", 0, 8), at("B", 8, 14), at("C", 8, 14), at("E", 14, 18)], [{ shape: 13, key: "C" }], THICK);
    expect(band(list)).toEqual(["A:0-40@0-8", "B:10-13@8-14", "B:17-20@8-14", "C:25-35@8-14*", "E:28-32@14-18"]);
  });
  it("case 9: an inner that runs out to the side goes on past the outer's edge", () => {
    const side = designOf(outline([A, area("F", rect(30, 5, 50, 15), 14, [], true)]));
    const list = bandsOf(through, side, [at("A", 0, 8), at("F", 8, 14)], [], THICK);
    expect(band(list)).toEqual(["A:0-40@0-8", "F:30-50@8-14"]);
  });
  it("case 11: a round hole with an id of its own inside a level is a band of its own", () => {
    const hole: DesignRegion = { id: 20, outer: circle(15, 10, 3.8), holes: [], feature: { model: 1, key: "hole", kind: "hole", floor: 13, hole: { diameter: 7.6, end: "flat" } as never } };
    const both = designOf(part, hole);
    const list = bandsOf(through, both, [at("B", 8, 14), { shape: 20, label: "20", start: 14, end: 15 }], [{ shape: 20 }], THICK);
    expect(list.map((b) => [b.label, Math.round(b.t0 * 10) / 10, Math.round(b.t1 * 10) / 10, b.from, b.to, b.picked])).toEqual([["B", 10, 20, 8, 14, false], ["20", 11.2, 18.8, 14, 15, true]]);
  });
  it("is cut at the stock's bottom for a cut through", () => {
    expect(bandsOf(through, design, [at("A", 0, 40)], [], THICK)[0].to).toBe(THICK);
  });
});

describe("the part's floors", () => {
  it("are dashed at the deepest floor where levels lie inside each other", () => {
    const floors = floorsOf(through, floorAreas(design, [{ shape: 13, key: "B" }], THICK));
    expect(floors.map((f) => [f.t0, f.t1, f.depth])).toEqual([[0, 10, 8], [10, 20, 14], [20, 25, 8], [25, 28, 14], [28, 32, 18], [32, 35, 14], [35, 40, 8]]);
  });
  it("leave a gap where the part has no floor", () => {
    const floors = floorsOf(across(30), floorAreas(design, [{ shape: 13, key: "B" }], THICK));
    expect(floors).toEqual([]);
  });
  it("hold a round hole's own floor inside a level", () => {
    const hole: DesignRegion = { id: 20, outer: circle(15, 10, 3), holes: [], feature: { model: 1, key: "hole", kind: "hole", floor: 13 } };
    const floors = floorsOf(through, floorAreas(designOf(part, hole), [{ shape: 13, key: "B" }, { shape: 20 }], THICK));
    expect(floors.find((f) => f.t0 < 15 && f.t1 > 15)?.depth).toBe(15);
  });
  it("are told once for a shape that two members name", () => {
    expect(floorAreas(design, [{ shape: 13, key: "B" }, { shape: 13, key: "C" }], THICK)).toHaveLength(4);
  });
});

describe("the wood as it stands", () => {
  it("is the heights along the line, equal neighbours joined", () => {
    expect(woodAlong({ length: 40, wood: [0, 0, 3, 3, 3] }, 40)!.map((w) => [w.t0, w.t1, w.depth])).toEqual([[0, 15, 0], [15, 40, 3]]);
  });
  it("is unknown while the core has not said, or said nothing of the line", () => {
    expect(woodAlong(undefined, 40)).toBeNull();
    expect(woodAlong({ length: 40, wood: [] }, 40)).toBeNull();
    expect(woodAlong({ length: 40, wood: [0, Number.NaN] }, 40)).toBeNull();
  });
  it("covers the line from end to end", () => {
    const wood = woodAlong({ length: 40, wood: [1, 2, 1] }, 40)!;
    expect(wood[0].t0).toBe(0);
    expect(wood.at(-1)!.t1).toBe(40);
  });
});

describe("a dragged end", () => {
  const held = { start: 3, end: 22.75, holds: [3, 22.75, 15] };
  it("moves in steps of a quarter of a millimetre", () => {
    expect(snapDepth(7.1, [])).toBe(7);
    expect(snapDepth(7.2, [])).toBe(7.25);
  });
  it("holds on to the wood's top, the part's floor and the bit's reach", () => {
    expect(snapDepth(3.3, [3, 22.75])).toBe(3);
    expect(snapDepth(22.4, [3, 22.75])).toBe(22.75);
    expect(snapDepth(10, [3, 22.75])).toBe(10);
  });
  it("keeps a start a step above the end, and an end a step below the start", () => {
    expect(draggedTo("start", 30, held, THICK)).toBe(22.5);
    expect(draggedTo("depth", 0, held, THICK)).toBe(3.25);
    expect(draggedTo("start", -4, held, THICK)).toBe(0);
    expect(draggedTo("depth", 99, held, THICK)).toBe(THICK);
  });
  it("moves a step by the arrow keys, ten with Shift, and stops at its limits", () => {
    expect(nudgedTo("depth", 10, 1, false, held, THICK)).toBe(10.25);
    expect(nudgedTo("depth", 10, -1, true, held, THICK)).toBe(7.5);
    expect(nudgedTo("depth", 27.9, 1, true, held, THICK)).toBe(THICK);
    expect(nudgedTo("start", 22.5, 1, false, held, THICK)).toBe(22.5);
    expect(nudgedTo("start", 0.1, -1, false, held, THICK)).toBe(0);
  });
});

describe("the words on the bit's reach", () => {
  it("say the wood beside the bit against its cutting edge", () => {
    expect(reachWords(12, 0, 12)).toEqual({ text: "12 mm of material beside the bit, 12 mm of cutting edge: reaches", ok: true });
    expect(reachWords(14.5, 3, 8)).toEqual({ text: "11.5 mm of material beside the bit, 8 mm of cutting edge: too short", ok: false });
  });
  it("say nothing without a cutting length or without the wood", () => {
    expect(reachWords(12, 0, null)).toBeNull();
    expect(reachWords(12, 0, 0)).toBeNull();
    expect(reachWords(12, null, 12)).toBeNull();
  });
});

describe("the letters of levels in the drawing", () => {
  it("lie on their own area, off the levels inside it", () => {
    const marks = levelMarks(design, [{ shape: 13, key: "A", label: "A" }, { shape: 13, key: "B", label: "B" }, { shape: 5, label: "5" }], [{ shape: 13, key: "B" }]);
    expect(marks.map((m) => [m.text, m.picked])).toEqual([["A", false], ["B", true]]);
    const a = marks[0];
    const inB = a.x > 10 && a.x < 20 && a.y > 5 && a.y < 15;
    const inC = a.x > 25 && a.x < 35 && a.y > 5 && a.y < 15;
    expect(inB || inC).toBe(false);
  });
});

describe("pointing at a row of levels", () => {
  it("lights every level of the row, not only the first", () => {
    const target = targetOfMembers([{ shape: 13, key: "B" }, { shape: 13, key: "C" }, { shape: 14, key: "X" }])!;
    expect(target).toEqual({ shape: 13, key: "B", alsoLevels: [{ shape: 13, key: "C" }, { shape: 14, key: "X" }] });
    expect([pointedLevel(target, 13, "B"), pointedLevel(target, 13, "C"), pointedLevel(target, 14, "X"), pointedLevel(target, 13, "A")]).toEqual([true, true, true, false]);
    expect(pointedWhole(target, 13)).toBe(false);
  });
  it("points at shapes whole for a row of shapes, as before", () => {
    expect(targetOfMembers([{ shape: 4 }, { shape: 5 }])).toEqual({ shape: 4, also: [5] });
    expect(targetOfMembers([])).toBeNull();
  });
  it("is the same target only where the levels beside it are the same", () => {
    const [a, b] = [targetOfMembers([{ shape: 1, key: "a" }, { shape: 1, key: "b" }]), targetOfMembers([{ shape: 1, key: "a" }, { shape: 1, key: "c" }])];
    expect(sameTargets(a, a)).toBe(true);
    expect(sameTargets(a, b)).toBe(false);
  });
});

describe("the marks of levels in the drawing", () => {
  // A level D 18 wide at the part's edge, open to the side: its ring runs on past the part's, so no vertex of it lies inside level A.
  const edgeA = area("A", rect(0, 0, 40, 80), 20);
  const edgeD = area("D", rect(22, -5, 45, 85), 14, [], true);
  const edge = designOf(outline([edgeA, edgeD]));
  const on = (d: Design) => d.regions[0].feature!.areas!.map((a) => ({ shape: 13, key: a.key!, label: a.key! }));

  it("lies in the part of its level that no other takes, also where the other runs out past its edge", () => {
    const [a, d] = levelMarks(edge, on(edge), [], 1);
    expect(a.x).toBeLessThan(22);
    expect(d.x).toBeGreaterThan(22);
  });

  it("has no two marks within a mark's width of each other, nor one of a point to avoid", () => {
    const same = designOf(outline([area("A", rect(0, 0, 10, 10), 20), area("B", rect(0, 0, 10, 10), 20)]));
    const marks = levelMarks(same, on(same), [], 2, [{ x: 5, y: 5 }]);
    const spots = [...marks.map((m) => [m.x, m.y]), [5, 5]];
    for (let i = 0; i < spots.length; i++) for (let j = i + 1; j < spots.length; j++) expect(Math.hypot(spots[i][0] - spots[j][0], spots[i][1] - spots[j][1])).toBeGreaterThanOrEqual(4 - 1e-6);
  });

  it("leaves out a level with no room", () => {
    const tight = designOf(outline([area("A", rect(0, 0, 10, 10), 20), area("B", rect(0, 0, 10, 10), 20)]));
    expect(levelMarks(tight, on(tight), [], 20).length).toBeLessThan(2);
  });
});

describe("the letters over the cuts of the side view", () => {
  const b = (member: string, t0: number, t1: number, to: number): ReturnType<typeof bandsOf>[number] => ({ member, label: member, t0, t1, from: 0, to, picked: false });

  it("give an outer area its letter over what is left on one side of the inner one, and the inner its own", () => {
    const labels = bandLabels([b("A", 0, 40, 8), b("B", 10, 20, 14)], 4);
    expect(labels.map((l) => [l.member, l.t])).toEqual([["A", 30], ["B", 15]]);
  });

  it("leave out one only where there is no room", () => {
    expect(bandLabels([b("A", 0, 40, 8), b("B", 1, 39, 14)], 4).map((l) => l.member)).toEqual(["B"]);
  });

  it("give two inner pockets and their outer a letter each", () => {
    expect(bandLabels([b("A", 0, 40, 8), b("B", 5, 15, 14), b("C", 25, 35, 14)], 4).map((l) => l.member)).toEqual(["A", "B", "C"]);
  });
});

describe("the room the grips of From and To are kept on a phone", () => {
  it("is a margin on the right, where the wood ends before the grips", () => {
    const { gutter, right, k } = scaleFor(375, 106.5);
    expect(gutter + 106.5 * k).toBeLessThanOrEqual(375 - 80);
    expect(right).toBeGreaterThanOrEqual(80);
  });
  it("is small where the picture is wide", () => {
    expect(scaleFor(900, 106.5).right).toBeLessThan(20);
  });
});

describe("a press on a line", () => {
  it("is no drag until the pointer has moved 3 px, so a click alone changes nothing", () => {
    expect(dragBegun(100, 101)).toBe(false);
    expect(dragBegun(100, 102.9)).toBe(false);
    expect(dragBegun(100, 103)).toBe(true);
    expect(dragBegun(100, 97)).toBe(true);
  });
  it("keeps where it took hold: the line does not jump to the pointer", () => {
    // The line is at 200 px, the press at 208: the line stays 8 px above the pointer through the drag.
    const offset = grabOffset(200, 208);
    expect(offset).toBe(-8);
    // Picture at 50 px down the screen, 78 px of air, 4 px to the mm: the pointer at 208 asks of the line what it has already.
    expect(depthAtPointer(208, offset, 50, 78, 4)).toBeCloseTo((200 - 50 - 78) / 4);
    expect(depthAtPointer(228, offset, 50, 78, 4)).toBeCloseTo((220 - 50 - 78) / 4);
  });
});

describe("what each end holds on to", () => {
  const known = { woodTop: 3, ownStart: 0, ownEnd: 22.75, reachFrom: 3, edge: 12 };
  it("holds the From to the wood's top and the part's start, and the To to the part's floor and the bit's reach", () => {
    expect(holdsOf("start", known)).toEqual([3, 0]);
    expect(holdsOf("depth", known)).toEqual([22.75, 15]);
  });
  it("leaves out what is not known", () => {
    expect(holdsOf("start", { ...known, woodTop: null })).toEqual([0]);
    expect(holdsOf("depth", { ...known, ownEnd: null, reachFrom: null })).toEqual([]);
  });
});

describe("the grips of the two lines", () => {
  it("stay at their lines where those are far apart", () => {
    expect(pillShifts(100, 160, 28)).toEqual({ start: 0, depth: 0 });
  });
  it("move apart, the From up and the To down, where the lines are near, so that neither covers the other", () => {
    const { start, depth } = pillShifts(100, 108, 28);
    expect(start).toBeLessThan(0);
    expect(depth).toBeGreaterThan(0);
    expect(108 + depth - (100 + start)).toBeGreaterThanOrEqual(28);
  });
  it("leave the picture room to be dragged in", () => {
    expect(LEAST_HEIGHT).toBeGreaterThanOrEqual(160);
  });
});

describe("the mark of the level that is the top of an island", () => {
  it("lies on the island, and the level round it off it", () => {
    const island = rect(14, 14, 26, 26);
    const d = designOf(outline([area("S", rect(0, 0, 40, 40), 14, [island]), area("I", island, 20)]));
    const [s, i] = levelMarks(d, d.regions[0].feature!.areas!.map((a) => ({ shape: 13, key: a.key!, label: a.key! })), [], 1);
    expect(i.x).toBeGreaterThan(14);
    expect(i.x).toBeLessThan(26);
    expect(i.y).toBeGreaterThan(14);
    expect(i.y).toBeLessThan(26);
    expect(s.x > 14 && s.x < 26 && s.y > 14 && s.y < 26).toBe(false);
  });
});

describe("a letter over a narrow slot", () => {
  const slot = (member: string, t0: number, t1: number) => ({ member, label: member, t0, t1, from: 0, to: 8, picked: false });
  it("is kept where it fits at 9 px a character, and left out where it does not", () => {
    // At 1 px to the mm, a slot 10 wide fits a letter, one 8 wide does not.
    expect(bandLabels([slot("A", 0, 10)], 9)).toHaveLength(1);
    expect(bandLabels([slot("A", 0, 8)], 9)).toHaveLength(0);
  });
});

describe("the mark of a level in the drawing", () => {
  it("is round for a letter and long enough for Top and for a letter with its outline's id", () => {
    expect(markHalf("G", 1)).toBe(8.5);
    expect(markHalf("Top", 1)).toBeGreaterThan(14);
    expect(markHalf("13G", 2)).toBe(2 * markHalf("Top", 1));
  });
});
