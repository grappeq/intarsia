// The reach drawn as bands over the flat drawing: the bands from made-up answers of the core, where the tool's middle goes for a
// shape, what is marked and said, and the switch.

import { describe, expect, it } from "vitest";
import type { AtReachSpot, BarReach, Design, ReachStretch, ShapeCut, Task, Tool } from "../core/types";
import { bandsOf, labelRows, said, shapeSpots, shortLine, type ShapeSpot } from "./reachBands";
import { createReachView, REACH_VIEW_KEY } from "./reachView";

const stretch = (from: number, to: number, cuts: number | null, why: string | null = null): ReachStretch => ({ from, to, deepest: cuts, cuts, boundBy: cuts === null ? null : "axis", toTheAxis: null, why });

describe("the bands", () => {
  it("has no cut at both ends and beyond the tips, shallower bands with their depth and one label on the widest deepest", () => {
    const bands = bandsOf([stretch(15, 20, null, "the jaws"), stretch(20, 30, 4), stretch(30, 70, 10), stretch(70, 72, 8), stretch(72, 80, 10)], 100);
    expect(bands.map((b) => [b.from, b.to, b.kind, b.depth, b.label])).toEqual([
      [0, 20, "none", 0, "no cut"],
      [20, 30, "shallow", 4, "to 4"],
      [30, 70, "full", 10, "to 10"],
      [70, 72, "shallow", 8, "to 8"],
      [72, 80, "full", 10, null],
      [80, 100, "none", 0, "no cut"],
    ]);
  });

  it("merges neighbours of one depth, says a depth never deeper than it is, and takes 0 for no cut", () => {
    const bands = bandsOf([stretch(0, 10, 0), stretch(10, 20, 6.06), stretch(20, 30, 6.04), stretch(30, 40, 9.999)], 40);
    expect(bands.map((b) => [b.from, b.to, b.label])).toEqual([
      [0, 10, "no cut"],
      [10, 30, "to 6"],
      [30, 40, "to 9.9"],
    ]);
  });

  it("has none where the core gives no stretches, and no cut everywhere where no tool goes", () => {
    expect(bandsOf([], 100)).toEqual([]);
    expect(bandsOf([stretch(10, 90, null)], 100).map((b) => [b.from, b.to, b.kind])).toEqual([[0, 100, "none"]]);
  });

  it("puts labels that would run into one another in rows of their own", () => {
    const bands = bandsOf([stretch(0, 2, 4), stretch(2, 4, 5), stretch(4, 100, 10)], 100);
    expect(labelRows(bands, 2, 1)).toEqual([0, 1, 0]);
  });
});

const design: Design = {
  sourceName: "",
  width: 80,
  height: 20,
  scale: 2,
  mirror: false,
  regions: [{ id: 3, outer: [[10, 2], [30, 2], [30, 8], [10, 8]], holes: [] }],
  layers: [],
};
const tool = { id: "m", name: "Ø6", diameter: 6 } as unknown as Tool;
const cut = (more: Partial<ShapeCut> = {}) => ({ shape: 3, start: 0, depth: 5, through: false, ...more }) as ShapeCut;
const spots = (task: Partial<Task>, more: { angle?: number; cuts?: ShapeCut[]; of?: Design } = {}) =>
  shapeSpots({ design: more.of ?? design, task: task as Task, tool, cuts: more.cuts ?? [cut()], plan: [160, 40], angle: more.angle ?? 0, throughDepth: 42 });

describe("where the tool's middle goes for a shape", () => {
  it("keeps half the tool inside a pocket, X along the bar in the material's millimetres", () => {
    expect(spots({ type: "pocket" })).toEqual([{ shape: 3, spot: { from: 23, to: 57, across: [7, 13], depth: 5 } }]);
  });

  it("turns across over with the bar at 180 and leaves X, and takes a mirrored drawing", () => {
    expect(spots({ type: "pocket" }, { angle: 180 })[0].spot).toMatchObject({ from: 23, to: 57, across: [27, 33] });
    expect(spots({ type: "pocket" }, { of: { ...design, mirror: true } })[0].spot).toMatchObject({ from: 103, to: 137 });
  });

  it("goes outside, inside or on a contour's line, and to the middle of a hole", () => {
    expect(spots({ type: "contour", side: "outside" } as Task)[0].spot).toMatchObject({ from: 17, to: 63, across: [1, 19] });
    expect(spots({ type: "contour", side: "on" } as Task)[0].spot).toMatchObject({ from: 20, to: 60 });
    // The centre of area is the core's to say: the whole of the shape's box, which holds it.
    expect(spots({ type: "drill" })[0].spot).toMatchObject({ from: 20, to: 60, across: [4, 16] });
  });

  it("asks a cut right through as deep as it goes, and nothing of a shape with nothing to cut, a chamfer or a face on its edge", () => {
    expect(spots({ type: "contour", side: "on" } as Task, { cuts: [cut({ depth: null, through: true })] })[0].spot.depth).toBe(42);
    expect(spots({ type: "pocket" }, { cuts: [cut({ nothingToCut: "nothing" })] })).toEqual([]);
    expect(spots({ type: "chamfer" })).toEqual([]);
    expect(spots({ type: "pocket" }, { angle: 90 })).toEqual([]);
  });
});

const reach = (more: Partial<BarReach> = {}): BarReach => ({ refused: null, axisDepth: 10, stickOut: 12, least: 0, most: 30, toTheAxis: null, cuttingLength: null, stretches: [stretch(0, 100, 10)], spots: [], ...more });
const asked: ShapeSpot[] = [3, 4].map((shape) => ({ shape, spot: { from: 10, to: 20, depth: 5 } }));
const no: AtReachSpot = { stickOut: null, refused: [], uncutBar: false };
const refused = (line: string, stickOut: number | null, uncutBar = false): AtReachSpot => ({ stickOut, refused: [line], uncutBar });
const LINE = '"Ø6 v. 2" would pass over the chuck: no move goes that near. Keep its middle 8 mm or more from 15.';

describe("what is marked and said", () => {
  it("says nothing where no shape is refused", () => {
    expect(said(reach({ spots: [no, no] }), asked)).toEqual({ marked: [], line: null, detail: null });
  });

  it("marks the refused shape, says the core's first words and how far to stick the bit out, with the rest behind the mark", () => {
    const got = said(reach({ spots: [no, refused(LINE, 14.21)] }), asked);
    expect(got.marked).toEqual([4]);
    expect(got.line).toBe('Shape 4: "Ø6 v. 2" would pass over the chuck. Stick it out 14.3 mm.');
    expect(got.detail).toBe(LINE);
  });

  it("says where the bit cannot stick out so far, and no stick-out where it sticks out enough", () => {
    expect(said(reach({ spots: [refused(LINE, 31), refused(LINE, 20, true)] }), asked).line).toBe('Shapes 3, 4: "Ø6 v. 2" would pass over the chuck. It needs 31 mm out; this bit can be 30 at most.');
    expect(said(reach({ spots: [refused("Too deep: the edges are short.", 11, true), no] }), asked)).toMatchObject({ line: "Shape 3: Too deep.", detail: "Too deep: the edges are short. Counted over the bar as no step has cut it." });
  });

  it("says the core's line first and marks nothing where no step is cut on the bar at all, with its stretches or without", () => {
    const line = "The chuck's jaws are not checked on this bar: measure them there and tick it.";
    for (const stretches of [[], [stretch(0, 100, 10)]]) {
      expect(said(reach({ refused: line, stretches, spots: [refused(line, null)] }), asked)).toEqual({ marked: [], line: "No step is cut on the 4th axis until this is put right: The chuck's jaws are not checked on this bar.", detail: line, stopped: true });
    }
  });

  it("says of a bit that cannot sit so that it is that bit no file is made with", () => {
    const line = '"Ø6" cannot keep off the chuck.';
    expect(said(reach({ refused: line }), asked, [], "Ø6").line).toBe(`No file is made with this bit until this is put right: ${line}`);
  });

  it("cuts a line at a colon or a full stop outside the tool's name", () => {
    expect(shortLine('"1/8 in. mill" would hit the chuck: 2 mm are kept off it.')).toBe('"1/8 in. mill" would hit the chuck.');
    expect(shortLine("The cut goes 1.5 mm deep. More.")).toBe("The cut goes 1.5 mm deep.");
  });
});

describe("the switch", () => {
  const storage = () => {
    const kept = new Map<string, string>();
    return { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), kept };
  };

  it("is off until switched on, and is kept in the browser", () => {
    const store = storage();
    const view = createReachView(() => store);
    expect(view.get()).toBe(false);
    let heard = 0;
    view.hear(() => heard++);
    view.set(true);
    expect([view.get(), heard, store.kept.get(REACH_VIEW_KEY)]).toEqual([true, 1, "on"]);
    expect(createReachView(() => store).get()).toBe(true);
  });

  it("is off where the browser keeps nothing", () => {
    const view = createReachView(() => {
      throw new Error("no storage");
    });
    expect(view.get()).toBe(false);
    view.set(true);
    expect(view.get()).toBe(true);
  });
});
