// stock_set for a bar on the 4th axis makes the project the panel makes of the same numbers, for each far end a bar can have, and
// answers what a bar no longer takes without changing anything.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Project, ToolLists } from "../core/types";
import { holdOn, setBarDiameter, setBarLength, setBarShape, setFace, setFarEnd, type AxisResult } from "../state/axis";
import { fitStock } from "../state/axisFit";
import { DEFAULT_MACHINE, emptyDesign, newProject } from "../state/model";
import { axisStock } from "./axisStock";

type Far = "chuck" | "tailstock" | "none";
const lists = {} as ToolLists;

const ok = (r: AxisResult): Project => {
  if ("refused" in r) throw new Error(r.refused);
  return r.project;
};

function board(far: Far, scale = 1): Project {
  const made = newProject("Bar");
  return {
    ...made,
    machine: { ...DEFAULT_MACHINE, axis: { farEnd: far } },
    base: { thickness: 30, material: "hardwood" },
    design: { ...emptyDesign(), width: 185 / scale, height: 40, scale, regions: [{ id: 0, outer: [[30, 10], [70, 10], [70, 20], [30, 20]], holes: [] }] },
  };
}

const stocked = (project: Project, input: Record<string, unknown>): Project => ok(axisStock(project, input, lists));

describe.each(["chuck", "tailstock", "none"] as const)("a bar whose far end has %s", (far) => {
  const held = far !== "none";

  it("is the same project by one call as by hand", () => {
    const start = board(far);
    const hand = ok(setBarLength(ok(setFarEnd(ok(holdOn(start, "axis")), held)), 150));
    expect(stocked(start, { held: "axis", tailstock: held, width: 150 })).toEqual(hand);
    expect(hand.base.lengthNotSaid).toBeUndefined();
    expect(hand.design!.width).toBe(150);
  });

  it("is the same project, round, with a face said, a fit and a scaled drawing", () => {
    const start = board(far, 2);
    let hand = ok(holdOn(start, "axis"));
    hand = ok(setBarDiameter(ok(setBarShape(hand, "round")), 40));
    hand = ok(setBarLength(ok(setFarEnd(ok(setFace(hand, "inner")), held)), 150));
    const fitted = fitStock(hand, 5);
    if (!("project" in fitted)) throw new Error(fitted.refused);
    const input = { held: "axis", bar: "round", diameter: 40, heldOn: "inner", tailstock: held, width: 150 };
    const agent = stocked(start, input);
    expect(agent).toEqual(hand);
    expect(agent.design!.width).toBe(75);
    expect(axisStock(agent, { fitToShapes: 5 }, lists)).toEqual({ project: fitted.project, fit: fitted.said });
  });

  it("says the length in a call after the one that held it, and takes it back with null", () => {
    const first = stocked(board(far), { held: "axis", tailstock: held });
    expect(first.base.lengthNotSaid).toBe(true);
    const said = stocked(first, { width: 120 });
    expect(said).toEqual(ok(setBarLength(first, 120)));
    expect(stocked(said, { width: null }).base.lengthNotSaid).toBe(true);
  });
});

describe("what a bar no longer takes", () => {
  it.each([{ sticksOut: 120 }, { inFarChuck: 10 }, { sticksOut: null, width: 100 }])("is answered with what to give: %j", (input) => {
    const made = axisStock(stocked(board("tailstock"), { held: "axis", width: 150 }), input, lists);
    expect("refused" in made && made.refused).toMatch(/not taken any more: give width/);
  });

  it("is answered on the bed too, and width null there is refused", () => {
    expect(axisStock(board("none"), { inFarChuck: 0 }, lists)).toMatchObject({ refused: expect.stringContaining("give width") });
    expect(axisStock(board("none"), { width: null }, lists)).toEqual({ refused: "The stock is held on the bed." });
  });
});

describe("a far end said against what a length typed makes of it", () => {
  it("is refused, not overruled", () => {
    const two = stocked(board("chuck"), { held: "axis" });
    expect(axisStock(two, { tailstock: false, width: 150 }, lists)).toMatchObject({ refused: expect.stringContaining("without tailstock false") });
    expect(axisStock(board("none"), { held: "axis", tailstock: true, width: 150 }, lists)).toMatchObject({ refused: expect.stringContaining("without tailstock true") });
  });

  it("is not given with width and fitToShapes together", () => {
    expect(axisStock(board("none"), { held: "axis", width: 150, fitToShapes: 5 }, lists)).toMatchObject({ refused: expect.stringContaining("not both") });
  });
});
