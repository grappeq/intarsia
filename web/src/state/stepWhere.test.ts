// What a step is held to where the material lies other than it first did: the thickness and the lie at the step, in the readers that
// used the first lie's, and that nothing changes with no turn.

import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, FacingOp, PlacedModel, Project, Step, StepSide, Tool, TurnStep } from "../core/types";
import { withDepthFollowing, withDepthToPart } from "../model/facingDepth";
import { sidesCache } from "./sidesCache";
import { initial, reducer } from "./store";
import { stepWhereBy, stepWhereNew, stepWhereNow } from "./stepWhere";
import { filesMissing } from "./stepRun";
import { sidesKey } from "./turn";
import { missingFor } from "./model";

const FIRST = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
/** Stood on its back edge: the stock's depth is its thickness. */
const BACK_UP = [[1, 0, 0], [0, 0, 1], [0, -1, 0]];
const FLIPPED = [[1, 0, 0], [0, -1, 0], [0, 0, -1]];
const side = (stepId: string, rotation: number[][]): StepSide => ({ stepId, side: 1, sideName: "side", face: "top", stretch: 0, lie: null, rotation });

const square = (x0: number, y0: number, x1: number, y1: number) => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] as [number, number][];
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "1.step", up: "+z", at: [10, 10], size: [40, 30, 6] };
/** A stock 110 by 70, 10 thick as it first lies (70 as it stands on its back edge): a part 6 high with its outline (11) and a hole shape (7). */
const design = (): Design => ({
  sourceName: "", width: 110, height: 70, scale: 1, mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "1.step", model: 1 }],
  regions: [
    { id: 11, layer: 1, outer: square(10, 10, 50, 40), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } },
    { id: 7, layer: 1, outer: square(20, 20, 24, 24), holes: [], feature: { model: 1, key: "hole@0", kind: "hole", floor: 0 } },
    { id: 12, layer: 0, outer: square(80, 50, 90, 60), holes: [] },
  ],
  models: [part],
});
const facing = (regionIds: number[], depth = 0.5): Step =>
  ({ id: "f", name: "Facing 1", material: "hardwood", regionIds, task: { type: "facing", above: 0, depth, margin: 0, pattern: "raster", toolId: null } }) as Step;
const contour = (depth: number): Step =>
  ({ id: "c", name: "Contour 1", material: "hardwood", regionIds: [7], task: { type: "contour", toolId: "v", fromModel: { depths: { "7": depth } } } }) as unknown as Step;
const turn = (): Step => ({ id: "t", name: "Turn 1", material: "hardwood", regionIds: [], task: { type: "turn", about: "x", angle: 270 } as TurnStep });
const vbit = { id: "v", name: "V", kind: "v_bit", cutting: [] } as unknown as Tool;
const project = (steps: Step[]): Project =>
  ({ id: "p", name: "p", design: design(), steps, tools: [], base: { thickness: 10, material: "hardwood" } }) as unknown as Project;
const THROUGH = "Shape 7 goes right through the stock, which a V-bit does not cut: choose an end mill, or take it out.";

describe("where a step is cut", () => {
  it("is the first lie's with no turn, for a step the sides do not name, and as the sides say otherwise", () => {
    const p = project([]);
    expect(stepWhereBy([], "f", p)).toEqual({ thickness: 10, lie: null });
    expect(stepWhereBy([side("a", FIRST)], "zzz", p)).toEqual({ thickness: 10, lie: null });
    expect(stepWhereBy([side("a", FIRST), side("b", BACK_UP)], "b", p)).toEqual({ thickness: 70, lie: BACK_UP });
    expect(stepWhereBy([side("b", FLIPPED)], "b", p).thickness).toBe(10);
  });
  it("is, for a step about to be put in, where the step before it lies", () => {
    const sides = [side("a", FIRST), side("t", BACK_UP)];
    const steps = [{ id: "a" }, { id: "t" }];
    expect(stepWhereNew(sides, steps, {}, project([])).thickness).toBe(70);
    expect(stepWhereNew(sides, steps, { index: 2 }, project([])).thickness).toBe(70);
    expect(stepWhereNew(sides, steps, { index: 1 }, project([])).thickness).toBe(10);
    expect(stepWhereNew(sides, steps, { index: 0 }, project([])).thickness).toBe(10);
    expect(stepWhereNew(sides, steps, { after: "a" }, project([])).thickness).toBe(10);
    expect(stepWhereNew(sides, steps, { after: "t" }, project([])).thickness).toBe(70);
    expect(stepWhereNew([], steps, {}, project([])).thickness).toBe(10);
  });
});

describe("a facing's depth from the part, where the material lies", () => {
  it("is as ever in the first lie, 4 mm of a 10 stock, and none with the material turned over, where the part lies at the top", () => {
    expect(withDepthToPart(facing([11]), design(), 10, null).task).toMatchObject({ depth: 4 });
    expect(withDepthToPart(facing([11]), design(), 10, FIRST).task).toMatchObject({ depth: 4 });
    // The part lies on the stock's bottom: turned over it reaches the top, and 4 mm would be cut out of it.
    const step = facing([11]);
    expect(withDepthToPart(step, design(), 10, FLIPPED)).toBe(step);
  });
  it("is down to the part's side with an edge up, never its height taken from the stock's depth", () => {
    // Held to the stock's depth of 70, the part's 6 would give 64. The part's side lies 10 below the edge that is up.
    expect(withDepthToPart(facing([11]), design(), 70, BACK_UP).task).toMatchObject({ depth: 10 });
    // A depth of 0.5 there is one somebody typed: it stays when the shapes change.
    const follow = withDepthFollowing(facing([], 0.5), { ...facing([11], 0.5) }, design(), 70, 0.5, BACK_UP);
    expect((follow.task as FacingOp).depth).toBe(0.5);
  });
});

describe("what a step lacks, held to the stock as it lies", () => {
  const sides = (rotation: number[][]) => [side("c", rotation)];
  it("is a V-bit through at a depth of the stock's thickness as it lies: 10 is through a stock 10 thick, not one 70 deep", () => {
    expect(missingFor(contour(10), design(), () => vbit, 10, null)).toBe(THROUGH);
    expect(missingFor(contour(10), design(), () => vbit, 70, null)).toBeNull();
  });
  describe("by the sides the page has", () => {
    beforeEach(() => {
      const p = project([turn(), contour(30)]);
      sidesCache.ask(p.id, sidesKey(p.steps), async () => sides(BACK_UP));
    });
    it("reads the step's own: a cut of 30 is through a stock 10 thick, not one 70 deep", async () => {
      await Promise.resolve();
      const p = project([turn(), contour(30)]);
      expect(stepWhereNow(p, "c").thickness).toBe(70);
      const state = { tools: [vbit], project: p, lists: {} } as unknown as Parameters<typeof filesMissing>[0];
      expect(filesMissing(state, p.steps[1], null)).not.toBe(THROUGH);
      const first = { ...p, steps: [contour(30)] };
      expect(filesMissing({ ...state, project: first }, first.steps[0], null)).toBe(THROUGH);
    });
  });
});

describe("a click that fills a facing in", () => {
  it("is held to the lie the facing is cut in, by the sides the page has", async () => {
    const p = project([turn(), { ...facing([12], 0.5), id: "g" }]);
    sidesCache.ask(p.id, sidesKey(p.steps), async () => [side("g", BACK_UP)]);
    await Promise.resolve();
    expect(stepWhereNow(p, "g").lie).toEqual(BACK_UP);
    const state = { ...initial, project: p, activeStepId: "g", stage: "drawing" as const };
    const next = reducer(state, { type: "clickRegion", id: 11 });
    const depth = (next.project.steps.find((s) => s.id === "g")!.task as FacingOp).depth;
    expect(depth).toBe(0.5);
    // With no turn, the same click gives the part's own: 4 mm.
    const plain = project([{ ...facing([12], 0.5), id: "g" }]);
    const nextPlain = reducer({ ...initial, project: plain, activeStepId: "g", stage: "drawing" as const }, { type: "clickRegion", id: 11 });
    expect((nextPlain.project.steps[0].task as FacingOp).depth).toBe(4);
  });
});
