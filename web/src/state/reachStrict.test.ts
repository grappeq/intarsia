// The marks over the drawing are never less strict than the build: each kind of step is asked where the build takes the tool, and what
// is not marked is said. The sizes are made up.

import { describe, expect, it, vi } from "vitest";

// The page's core is a worker: the tests hand in their own.
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { BarReach, Design, Project, ReachAsk, ShapeCut, Step, Task, Tool } from "../core/types";
import { heldPicture, PICTURE } from "../components/barPicture";
import { jawPicture, type PictureInput } from "./jawPictures";
import { DEFAULT_SETUP, newProject } from "./model";
import { askReach, questionOf, type ReachCore } from "./reachAsked";
import { facingMargin, leftOut, notMarked, said, shapeSpots, toldFacts } from "./reachBands";
import { countedFor } from "./reachBit";
import { reachLine } from "./reachLayer";

const mill = { id: "m", name: "Ø6", kind: "flat_end", diameter: 6 } as Tool;
const rect = (id: number, x0: number, x1: number) => ({ id, outer: [[x0, 10], [x1, 10], [x1, 20], [x0, 20]] as [number, number][], holes: [] });
const design: Design = { sourceName: "", width: 160, height: 40, scale: 1, mirror: false, regions: [rect(1, 30, 50), rect(2, 90, 100)] };
const cut = (shape: number, more: Partial<ShapeCut> = {}): ShapeCut => ({ shape, start: 0, depth: 5, through: false, ...more });
const of = (task: object, cuts: ShapeCut[], more: object = {}) =>
  shapeSpots({ design, task: task as Task, tool: mill, cuts, plan: [160, 40], angle: 0, throughDepth: 40.2, ...more });

describe("a facing", () => {
  it("is asked the one rectangle it cuts, round all its shapes, the margin and the stop beyond them", () => {
    const task = { type: "facing", margin: 2, stop: "past", stopPast: 3 };
    const spots = of(task, [cut(1), cut(2)]);
    // 30 to 100 and 10 to 20, grown by the margin of 2, the tool's middle 3 further.
    expect(spots.map((s) => [s.shape, s.spot.from, s.spot.to, s.spot.across])).toEqual([
      [1, 25, 105, [5, 25]],
      [2, 25, 105, [5, 25]],
    ]);
    expect(of({ ...task, stop: "inside" }, [cut(1), cut(2)])[0].spot.from).toBe(31);
    expect(of({ type: "facing", margin: 2 }, [cut(1), cut(2)])[0].spot.from).toBe(28);
  });

  it("takes the inlays' margin where it says so", () => {
    const facing = { id: "f", regionIds: [1], task: { type: "facing", margin: 1, marginAuto: true } } as unknown as Step;
    const inlay = { id: "v", regionIds: [1], task: { type: "vcarve", plugMargin: 4 } } as unknown as Step;
    expect(facingMargin([facing, inlay], facing)).toBe(4);
    expect(facingMargin([facing], facing)).toBe(1);
  });
});

describe("a contour", () => {
  it("runs on the side the shape's cut gives, not the task's", () => {
    const task = { type: "contour", side: "inside" };
    expect(of(task, [cut(1, { side: "outside" })])[0].spot).toMatchObject({ from: 27, to: 53, across: [7, 23] });
    expect(of(task, [cut(1)])[0].spot).toMatchObject({ from: 33, to: 47 });
    // A roughing pass outside stays the finishing allowance further out.
    expect(of(task, [cut(1, { side: "outside" })], { allowance: 0.5 })[0].spot.from).toBe(26.5);
  });
});

describe("a drilling", () => {
  it("is asked nothing of its shapes: its holes are the core's", () => {
    expect(of({ type: "drill", depth: null }, [cut(1, { depth: null, through: true })], { tool: { ...mill, kind: "drill" } })).toEqual([]);
  });

  it("is asked for its holes with the step's id, and marked from what the core says of each, by every one of its refusals", async () => {
    const hole = (shape: number, refused: string[], stickOut: number | null = null) => ({ shape, from: 40, across: 15, depth: 6, through: false, stickOut, refused, uncutBar: false });
    const asks: ReachAsk[] = [];
    let cutsAsked = 0;
    const core: ReachCore = {
      cuts: async () => (cutsAsked++, { cuts: [] }),
      reach: async (_, ask) => (asks.push(ask), reach(ask, { holes: [hole(1, []), hole(2, ["The collet comes too near."], 14.21)], holesRefused: [] })),
    };
    const { question } = questionOf(project(["m"], "drill"), "s", [mill], null) as { question: Parameters<typeof askReach>[1] };
    const got = await askReach(core, question);
    expect([cutsAsked, asks.map((a) => [a.holesOf, a.spots])]).toEqual([0, [["s", undefined]]]);
    expect(got.spots.map((s) => [s.shape, s.spot.from, s.spot.across, s.spot.depth])).toEqual([[1, 40, [15, 15], 6], [2, 40, [15, 15], 6]]);
    expect(got.said).toMatchObject({ marked: [2], line: "Shape 2: The collet comes too near. Stick it out 14.3 mm." });
  });

  it("says the shapes are not checked where the holes cannot be said", async () => {
    const core: ReachCore = { cuts: async () => null, reach: async (_, ask) => reach(ask, { holes: [], holesRefused: ["A step is refused: why.", "And this."] }) };
    const { question } = questionOf(project(["m"], "drill"), "s", [mill], null) as { question: Parameters<typeof askReach>[1] };
    expect((await askReach(core, question)).said).toEqual({ marked: [], line: "Shapes are not checked: A step is refused.", detail: "A step is refused: why. And this." });
  });
});

describe("what is not marked is said", () => {
  it("names the kinds whose cut the page cannot know, and the lying", () => {
    expect(notMarked({ type: "chamfer" } as Task, 0)).toBe("Chamfers are not marked.");
    expect(notMarked({ type: "thread" } as Task, 0)).toBe("Threads are not marked.");
    expect(notMarked({ type: "vcarve" } as Task, 0)).toBe("Inlays are not marked.");
    expect(notMarked({ type: "pocket", fromModel: { toModel: {} } } as Task, 0)).toBe("A pocket down to the part is not marked.");
    expect(notMarked({ type: "pocket" } as Task, 270)).toBe("Not marked with the bar at 270°.");
    expect(notMarked({ type: "pocket" } as Task, 180)).toBeNull();
    expect(of({ type: "thread" }, [cut(1)])).toEqual([]);
  });

  it("leaves a pocket that runs past a part's open edge unmarked, and says which shape", () => {
    const open = { ...rect(1, 30, 50), feature: { kind: "outline", model: 1, key: "k", floor: 0, areas: [{ outer: rect(1, 30, 50).outer, floor: 1, open: true }] } };
    const with_ = { ...design, regions: [open, rect(2, 90, 100)] } as Design;
    const task = { type: "pocket", fromModel: {} } as Task;
    expect(shapeSpots({ design: with_, task, tool: mill, cuts: [cut(1), cut(2)], plan: [160, 40], angle: 0, throughDepth: 40 }).map((s) => s.shape)).toEqual([2]);
    expect(leftOut(with_, task, [cut(1), cut(2)])).toBe("Shape 1 is not marked: cut past the part's open edges.");
    expect(leftOut(with_, { type: "pocket", fromModel: { margin: 0 } } as Task, [cut(1)])).toBeNull();
  });
});

const small = { ...mill, id: "n", name: "Ø3", diameter: 3 } as Tool;
function project(tools: string[], type = "pocket"): Project {
  const step = { id: "s", name: "Pocket 1", regionIds: [1, 2], setup: DEFAULT_SETUP, task: { type, depth: 5, clearingToolIds: tools, toolId: tools[0] } } as unknown as Step;
  return { ...newProject("Bar"), design, base: { thickness: 40, material: "hardwood", held: "axis", bar: "rectangular" }, steps: [step], tools: [mill, small] };
}
const reach = (ask: ReachAsk, more: Partial<BarReach> = {}): BarReach => ({
  refused: null,
  axisDepth: 20,
  stickOut: 12.34,
  least: 0,
  most: 30,
  toTheAxis: null,
  cuttingLength: null,
  stretches: [],
  spots: (ask.spots ?? []).map(() => ({ stickOut: null, refused: (ask.tool as Tool).id === "n" ? ["The collet comes too near."] : [], uncutBar: false })),
  ...more,
});
const answer = async (tools: string[], chosen: string | null = null) => {
  const core: ReachCore = { cuts: async () => ({ cuts: [cut(1), cut(2)] }), reach: async (_, ask) => reach(ask) };
  const { question } = questionOf(project(tools), "s", [mill, small], chosen) as { question: Parameters<typeof askReach>[1] };
  return askReach(core, question);
};

describe("a step with several bits", () => {
  it("checks each of them for the shapes, and names the one that is refused", async () => {
    expect((await answer(["m", "n"])).said).toMatchObject({ marked: [1, 2], line: "Shapes 1, 2 with Ø3: The collet comes too near." });
    expect((await answer(["m"])).said.line).toBeNull();
  });

  it("does not name the bit twice where the core's line names it", () => {
    const line = 'The collet of "Ø3" would pass over the chuck\'s jaws.';
    const told = said(reach({ tool: small, angle: 0 }), [{ shape: 1, spot: { from: 0, to: 1, depth: 1 } }], [{ stickOut: null, refused: [line], uncutBar: false }], "Ø3");
    expect(told.line).toBe(`Shape 1: ${line}`);
  });

  it("says in facts how far out the bit is counted and that the length is not typed", async () => {
    const got = await answer(["m", "n"]);
    expect(toldFacts(got.reach, got)).toEqual([
      "Counted with the bit out 12.3 mm, the most a file lets it.",
      "Cutting length not typed: N is the room, not what it cuts.",
      "Shapes 1, 2 with Ø3: The collet comes too near.",
    ]);
  });
});

describe("what the picture's line counts for", () => {
  it("names the step and the bar's angle", () => {
    expect(countedFor(project(["m"]), 0)).toBe("For Pocket 1, the bar at 0°.");
    expect(countedFor(project(["m"]), -1)).toBe("For no step, the bar at 0°.");
  });

  it("never says the cutting edges longer than they are", () => {
    const stretches = [{ from: 0, to: 50, deepest: 5.96, cuts: 5.96, boundBy: "cuttingLength" as const, toTheAxis: null, why: null }];
    expect(reachLine(reach({ tool: mill, angle: 0 }, { stretches, cuttingLength: 5.96 }), false)!.line).toContain("Its cutting edges are 5.9 long.");
  });
});

describe("the pictures of a rectangular bar lying on its side", () => {
  // 66 by 20 first, turned to 90: 66 up, the axis 33 below its top.
  const held = { held: "axis", bar: "rectangular", length: 100, noToolGoes: undefined } as never;

  it("draws the bar as high as it lies for the reach, so that the shading starts at its surface", () => {
    const picture = heldPicture(held, 20, "Out of the jaws", 66)!;
    const ky = picture.bar.height / 66;
    expect(PICTURE.axis - 33 * ky).toBeCloseTo(picture.bar.y);
    expect(heldPicture(held, 20, "Out of the jaws")!.bar.height).toBe(18);
  });

  it("does so in the jaws' picture, the jaws gripping as before", () => {
    const jaws = { chuck: [{ from: 0, to: 10, radius: 40 }, { from: 10, to: null, radius: 40 }], secondChuck: null, readings: [80], gripsAt: 33, gripped: 33, steps: [{ from: 0, to: 10, inner: 33, outer: 40 }], mostIn: null } as never;
    const input: PictureInput = { jaws, half: 33, seen: 10, free: 80, said: true, clearance: 2, bodyRadius: 30, farEnd: "none", held: false, tailstockRadius: 10 };
    const bar = jawPicture(input).rects.find((r) => r.kind === "bar")!;
    expect([bar.y, bar.height]).toEqual([-10, 20]);
    expect(jawPicture(input).rects.find((r) => r.kind === "jaw" && r.y > 0)!.y).toBe(33);
  });
});
