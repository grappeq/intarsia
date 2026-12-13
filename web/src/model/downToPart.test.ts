// A Pocket that clears down to the part, as its panel makes it: the choice, the three numbers, who is offered it, the line under
// them and what keeps the step from being cut.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
import type { Design, DesignRegion, FromModel, Ring, ShapeCut, Step, Tool } from "../core/types";
import { missingFor, newProject, newStep, stepSummary } from "../state/model";
import { clearsOf, downToPartProblem, downToPartWords, firstBit, leastDeepest, levelsLine, offersDownToPart, toModelOf, toModelProblem, withClears, withToModelNumber } from "./downToPart";
import { tieOf, withTie } from "./tie";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const outline: DesignRegion = { id: 1, layer: 1, outer: square(0, 0, 80, 60), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } };
const outline2: DesignRegion = { id: 3, layer: 1, outer: square(90, 0, 120, 60), holes: [], feature: { model: 1, key: "outline@1", kind: "outline", floor: 0 } };
const hole: DesignRegion = { id: 2, layer: 1, outer: square(10, 10, 15, 15), holes: [], feature: { model: 1, key: "area@hole", kind: "area", floor: 0, top: 12 } };
const drawn: DesignRegion = { id: 4, layer: 0, outer: square(0, 0, 5, 5), holes: [] };
const design = (): Design => ({
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
  regions: [outline, hole, outline2, drawn],
  models: [{ id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [0, 0], size: [80, 60, 12] }],
});

function pocket(regionIds: number[] = [1], tie: FromModel = {}): Step {
  const blank = newStep("pocket", regionIds, [], newProject("x").setup);
  return withTie({ ...blank, id: "s" }, tie);
}
const on = (tie: FromModel = {}, ids: number[] = [1]) => pocket(ids, { toModel: {}, ...tie });

describe("who is offered the choice", () => {
  it("is a pocket tied to a part whose shapes are all outlines", () => {
    expect(offersDownToPart(pocket([1]), design())).toBe(true);
    expect(offersDownToPart(pocket([1, 3]), design())).toBe(true);
  });
  it("is nobody else", () => {
    expect(offersDownToPart(pocket([1, 2]), design())).toBe(false);
    expect(offersDownToPart(pocket([2]), design())).toBe(false);
    expect(offersDownToPart(pocket([]), design())).toBe(false);
    expect(offersDownToPart(pocket([1]), null)).toBe(false);
    // Not tied: drawn shapes.
    expect(offersDownToPart(newStep("pocket", [4], [], newProject("x").setup), design())).toBe(false);
    for (const type of ["contour", "chamfer", "drill"] as const) expect(offersDownToPart(withTie({ ...newStep(type, [1], [], newProject("x").setup), id: "c" }, {}), design())).toBe(false);
  });
  it("is not a pocket holding a bevel along part of the part's rim", () => {
    const partial: DesignRegion = {
      ...outline,
      id: 5,
      feature: { model: 1, key: "edge@40.00,0.75,11.25/w1.50", kind: "edge", floor: 10.5, top: 12, edge: { side: "outside", width: 1.5, angle: 45, along: { from: 0, to: 1 } } },
    };
    const withEdge = { ...design(), regions: [...design().regions, partial] };
    expect(offersDownToPart(pocket([1, 5]), withEdge)).toBe(false);
    expect(offersDownToPart(pocket([5]), withEdge)).toBe(false);
    expect(offersDownToPart(pocket([1]), withEdge)).toBe(true);
  });
});

describe("the choice", () => {
  it("turns it on as toModel {} and takes it away, keeping nothing of it", () => {
    const step = pocket([1], { leave: 0.5, levels: { "1": ["area@high"] }, depths: { "1": 9 } });
    expect(clearsOf(step)).toBe("levels");
    const down = withClears(step, "part");
    expect(clearsOf(down)).toBe("part");
    expect(toModelOf(down)).toEqual({});
    const numbers = withToModelNumber(down, "allowance", 0.3);
    expect(toModelOf(numbers)).toEqual({ allowance: 0.3 });
    const back = withClears(numbers, "levels");
    expect(clearsOf(back)).toBe("levels");
    expect("toModel" in (tieOf(back) ?? {})).toBe(false);
  });

  it("leaves leave, levels and depths as they were, on and off and back", () => {
    const step = pocket([1], { leave: 0.5, levels: { "1": ["area@high"] }, depths: { "1": 9 }, margin: 3 });
    const kept = { leave: 0.5, levels: { "1": ["area@high"] }, depths: { "1": 9 }, margin: 3 };
    const down = withClears(step, "part");
    expect(tieOf(down)).toEqual({ ...kept, toModel: {} });
    expect(tieOf(withClears(down, "levels"))).toEqual(kept);
  });

  it("changes nothing when it is already so, or the step is not tied or not a pocket", () => {
    const step = pocket();
    expect(withClears(step, "levels")).toBe(step);
    const down = on();
    expect(withClears(down, "part")).toBe(down);
    const untied = newStep("pocket", [4], [], newProject("x").setup);
    expect(withClears(untied, "part")).toBe(untied);
    const contour = withTie({ ...newStep("contour", [1], [], newProject("x").setup), id: "c" }, {});
    expect(withClears(contour, "part")).toBe(contour);
  });
});

describe("the three numbers", () => {
  it("are written as typed", () => {
    let step = on();
    step = withToModelNumber(step, "allowance", 0.3);
    step = withToModelNumber(step, "start", 2);
    step = withToModelNumber(step, "deepest", 9);
    expect(toModelOf(step)).toEqual({ allowance: 0.3, start: 2, deepest: 9 });
  });

  it("leave out 0 for the allowance and the start, and empty for any", () => {
    const step = on({ toModel: { allowance: 0.3, start: 2, deepest: 9 } });
    expect(toModelOf(withToModelNumber(step, "allowance", 0))).toEqual({ start: 2, deepest: 9 });
    expect(toModelOf(withToModelNumber(step, "start", 0))).toEqual({ allowance: 0.3, deepest: 9 });
    expect(toModelOf(withToModelNumber(step, "deepest", undefined))).toEqual({ allowance: 0.3, start: 2 });
    expect(toModelOf(withToModelNumber(step, "allowance", undefined))).toEqual({ start: 2, deepest: 9 });
    // The whole is still on, however empty: {} is on.
    const empty = withToModelNumber(withToModelNumber(withToModelNumber(step, "allowance", 0), "start", 0), "deepest", undefined);
    expect(toModelOf(empty)).toEqual({});
    expect(clearsOf(empty)).toBe("part");
  });

  it("keep the file's limits", () => {
    const step = on();
    expect(withToModelNumber(step, "allowance", 10.5)).toBe(step);
    expect(withToModelNumber(step, "allowance", -1)).toBe(step);
    expect(withToModelNumber(step, "start", -1)).toBe(step);
    expect(withToModelNumber(step, "deepest", 100001)).toBe(step);
    expect(withToModelNumber(step, "allowance", Number.NaN)).toBe(step);
    expect(toModelOf(withToModelNumber(step, "allowance", 10))).toEqual({ allowance: 10 });
  });

  it("never write a deepest that is not more than the start", () => {
    const step = on({ toModel: { start: 4 } });
    expect(withToModelNumber(step, "deepest", 4)).toBe(step);
    expect(withToModelNumber(step, "deepest", 3)).toBe(step);
    expect(withToModelNumber(step, "deepest", 0)).toBe(step);
    expect(toModelOf(withToModelNumber(step, "deepest", 4.5))).toEqual({ start: 4, deepest: 4.5 });
    expect(leastDeepest({ start: 4 })).toBeGreaterThan(4);
    expect(leastDeepest(undefined)).toBeGreaterThan(0);
  });

  it("change nothing for a value they already have, and nothing on a step that does not clear down to the part", () => {
    const step = on({ toModel: { start: 2 } });
    expect(withToModelNumber(step, "start", 2)).toBe(step);
    expect(withToModelNumber(step, "allowance", 0)).toBe(step);
    const plain = pocket();
    expect(withToModelNumber(plain, "allowance", 1)).toBe(plain);
  });

  it("keep what else the tie holds", () => {
    const step = on({ leave: 0.5, margin: 3 });
    expect(tieOf(withToModelNumber(step, "allowance", 0.2))).toEqual({ leave: 0.5, margin: 3, toModel: { allowance: 0.2 } });
  });
});

describe("what keeps it from being cut", () => {
  it("is a deepest not more than the start, said in a few words", () => {
    expect(toModelProblem({ start: 4, deepest: 4 })).toContain("more than");
    expect(toModelProblem({ deepest: 0 })).not.toBeNull();
    expect(toModelProblem({ start: 4, deepest: 5 })).toBeNull();
    expect(toModelProblem({ start: 4 })).toBeNull();
    expect(toModelProblem(undefined)).toBeNull();
  });

  it("is said by the step's missing line, with the shapes it is for", () => {
    const tools = () => undefined;
    const broken = { ...on({ toModel: { start: 4, deepest: 3 } }), clearingToolIds: ["t"] } as Step;
    expect(missingFor(broken, design(), tools)).toBe(toModelProblem({ start: 4, deepest: 3 }));
    const fine = on({ toModel: { start: 4, deepest: 8 } });
    expect(downToPartProblem(fine, design())).toBeNull();
    // On shapes that are no outlines the core refuses it.
    const mixed = on({}, [1, 2]);
    expect(downToPartProblem(mixed, design())).toBe("Down to the part is for a part's outline and its slopes only: take it away, or take the other shapes out.");
    expect(missingFor(mixed, design())).toContain("outline and its slopes only");
    // Without the drawing nothing is said of shapes.
    expect(downToPartProblem(mixed, null)).toBeNull();
    // A step that does not clear down to the part says nothing.
    expect(downToPartProblem(pocket([1, 2]), design())).toBeNull();
  });
});

describe("the line under the numbers", () => {
  const cut = (start: number, end: number, more: Partial<ShapeCut> = {}): ShapeCut => ({ shape: 1, start, depth: end, through: false, end, ...more });
  const bit = { diameter: 3, stepdown: 1.5 };

  it("says where the levels run and the bit", () => {
    expect(levelsLine([cut(0, 12)], bit)).toBe("From 0 to 12 mm. 3 mm bit, steps down of 1.5 mm at most.");
  });
  it("leaves out what is not known", () => {
    expect(levelsLine([cut(2, 12)], null)).toBe("From 2 to 12 mm.");
    expect(levelsLine(null, { diameter: 6 })).toBe("6 mm bit.");
    expect(levelsLine([], null)).toBeNull();
    expect(levelsLine(null, null)).toBeNull();
    expect(levelsLine([cut(0, 12, { nothingToCut: "x" })], null)).toBeNull();
  });
  it("takes the end of a cut through from its end", () => {
    expect(levelsLine([{ shape: 1, start: 0, depth: null, through: true, end: 14 }], null)).toBe("From 0 to 14 mm.");
  });
  it("spans all the outlines", () => {
    expect(levelsLine([cut(0, 8), cut(1, 12, { shape: 3 })], null)).toBe("From 0 to 12 mm.");
  });
  it("never counts the levels", () => {
    expect(levelsLine([cut(0, 12)], bit)).not.toMatch(/level/);
  });
});

describe("the bit", () => {
  const tool = { id: "t1", diameter: 3, cutting: [{ material: "hardwood", stepdown: 1.2 }] } as unknown as Tool;
  it("takes its stepdown from the step's own numbers, else the tool's row", () => {
    const step = on();
    expect(firstBit(step, tool, "hardwood")).toEqual({ diameter: 3, stepdown: 1.2 });
    expect(firstBit({ ...step, cutOverrides: { t1: { stepdown: 0.8 } } }, tool, "hardwood")).toEqual({ diameter: 3, stepdown: 0.8 });
    expect(firstBit(step, tool, "softwood")).toEqual({ diameter: 3 });
    expect(firstBit(step, undefined, "hardwood")).toBeNull();
  });
});

describe("the step's line in the list", () => {
  it("says down to the part, with the allowance when it is not 0", () => {
    expect(downToPartWords({})).toBe("down to the part");
    expect(downToPartWords({ allowance: 0.3 })).toBe("down to the part, 0.3 mm left");
    expect(stepSummary(on(), design())).toBe("Pocket, down to the part, 1 shape");
    expect(stepSummary(on({ toModel: { allowance: 0.3 } }), design())).toBe("Pocket, down to the part, 0.3 mm left, 1 shape");
    expect(stepSummary({ ...on(), task: { ...on().task, rest: true } } as Step, design())).toBe("Pocket, down to the part, 1 shape · only what is left");
  });
  it("says depths from the part of a pocket that does not", () => {
    expect(stepSummary(pocket(), design())).toBe("Pocket, depths from the part, 1 shape");
  });
});

describe("only what is left", () => {
  const withRest = (step: Step): Step => ({ ...step, task: { ...step.task, rest: true } }) as Step;
  it("is kept in the edit that chooses down to the part, and when going back", () => {
    const step = withRest(pocket([1], { leave: 0.5 }));
    const down = withClears(step, "part");
    expect((down.task as { rest?: boolean }).rest).toBe(true);
    expect(toModelOf(down)).toEqual({});
    expect((withClears(down, "levels").task as { rest?: boolean }).rest).toBe(true);
  });
  it("does not keep a step down to the part from being ready", () => {
    const both = withRest(on());
    expect(downToPartProblem(both, design())).toBeNull();
    expect(missingFor(both, design()) ?? "").not.toContain("Only what is left");
    expect(downToPartProblem(withRest(pocket()), design())).toBeNull();
  });
});

describe("the file's limits", () => {
  it("hold Start at to 0 to 100000, and say it", () => {
    const step = on();
    expect(withToModelNumber(step, "start", 200000)).toBe(step);
    expect(toModelOf(withToModelNumber(step, "start", 100000))).toEqual({ start: 100000 });
    expect(toModelProblem({ start: 200000 })).toContain("0 to 100000");
  });
});
