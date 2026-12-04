import { describe, expect, it } from "vitest";
import { byHandFacing, facingBeyond, facingDepthMin, facingReachLine, facingStops } from "./facingNumbers";
import { pictureTitle } from "./PictureChoice";
import type { FacingOp, Step } from "../core/types";
import { stepSummary, taskSettingsProblem } from "../state/model";

describe("the least depth a facing can be given", () => {
  it("is the surface when the cut starts below it by hand", () => {
    expect(facingDepthMin(false, null, 2, 0)).toBe(0);
  });

  it("is the top of the wood typed as standing above the surface", () => {
    expect(facingDepthMin(false, null, 0, 1.5)).toBe(-1.5);
    expect(facingDepthMin(false, null, 0, 0)).toBe(0);
    // A file written elsewhere may have both: the core still holds the depth to the wood above.
    expect(facingDepthMin(false, null, 2, 1.5)).toBe(-1.5);
  });

  it("is the height the list gives, and open while that is unknown or beside a start", () => {
    expect(facingDepthMin(true, 2, 0, 2)).toBe(-2);
    expect(facingDepthMin(true, null, 0, 0)).toBe(-Infinity);
    expect(facingDepthMin(true, 2, 1, 2)).toBe(-Infinity);
  });
});

describe("a facing taken off the list's height", () => {
  it("holds a depth to the rounded height", () => {
    expect(byHandFacing(7.333, -7.333)).toEqual({ above: 7.33, depth: -7.33 });
  });

  it("leaves a depth that is within it", () => {
    expect(byHandFacing(2, -1)).toEqual({ above: 2, depth: -1 });
    expect(byHandFacing(2, 3)).toEqual({ above: 2, depth: 3 });
    expect(byHandFacing(0, -1)).toEqual({ above: 0, depth: 0 });
  });
});

describe("where a facing's tool stops", () => {
  it("cuts nothing beyond the area inside it, its radius with its centre on the edge, and more past it", () => {
    expect(facingBeyond("inside", undefined, 3)).toBe(0);
    expect(facingBeyond("inside", 2, null)).toBe(0);
    expect(facingBeyond(undefined, undefined, 3)).toBe(3);
    expect(facingBeyond("edge", 5, 3)).toBe(3);
    // A 6 mm tool 1 mm past the edge cuts 4 mm beyond the area.
    expect(facingBeyond("past", 1, 3)).toBe(4);
    expect(facingBeyond("past", 1, null)).toBeNull();
    expect(facingBeyond("edge", undefined, null)).toBeNull();
  });

  it("is reported in one line under the choice", () => {
    expect(facingReachLine("past", 1, 3, false)).toBe("Cuts up to 4 mm beyond the area.");
    expect(facingReachLine("inside", undefined, 3, false)).toBe("Cuts nothing beyond the area.");
    expect(facingReachLine("inside", undefined, null, true)).toBe("Cuts nothing beyond the stock.");
    expect(facingReachLine(undefined, undefined, 1.5875, true)).toBe("Cuts up to 1.588 mm beyond the stock.");
    expect(facingReachLine("edge", undefined, null, false)).toBe("Cuts the tool's radius beyond the area.");
    expect(facingReachLine("past", 2, null, false)).toBe("Cuts 2 mm and the tool's radius beyond the area.");
  });

  it("is chosen from three, each with a tooltip of what it does", () => {
    const stops = facingStops(false);
    expect(stops.map((s) => [s.value, s.label])).toEqual([
      ["inside", "Inside"],
      ["edge", "On the edge"],
      ["past", "Past the edge"],
    ]);
    expect(stops[0].tip).toMatch(/nothing beyond it is touched, and its corners are left round/);
    expect(stops[1].tip).toMatch(/flat to its corners, and the tool cuts its radius beyond/);
    expect(stops[2].tip).toMatch(/for a clean edge all round/);
    expect(facingStops(true)[1].tip).toContain("the edge of the stock");
    // The tooltip says what it does, unless the option is greyed out, when it says why.
    expect(pictureTitle(stops[0])).toBe(stops[0].tip);
    expect(pictureTitle({ ...stops[0], off: "Not now." })).toBe("Not now.");
    expect(pictureTitle({})).toBeUndefined();
  });

  it("is in the step's line in the list only when it is not on the edge", () => {
    const step = (task: Partial<FacingOp>) =>
      ({ id: "f", name: "Facing", regionIds: [1, 2], task: { type: "facing", above: 0, depth: 0.5, margin: 0, pattern: "raster", toolId: null, ...task } }) as unknown as Step;
    expect(stepSummary(step({}))).toBe("Facing, over 2 shapes");
    expect(stepSummary(step({ stop: "edge" }))).toBe("Facing, over 2 shapes");
    expect(stepSummary(step({ stop: "inside" }))).toBe("Facing, inside the area, over 2 shapes");
    expect(stepSummary(step({ stop: "past", stopPast: 1.5, startDepth: 2 }))).toBe("Facing from 2 mm, 1.5 mm past the edge, over 2 shapes");
    expect(stepSummary({ ...step({ stop: "inside" }), regionIds: [] })).toBe("Facing, inside the edges, the whole stock");
  });

  it("is held to what the core keeps", () => {
    const task = (more: Partial<FacingOp>) => ({ type: "facing", above: 0, depth: 0.5, margin: 0, pattern: "raster", toolId: null, ...more });
    expect(taskSettingsProblem(task({}))).toBeNull();
    expect(taskSettingsProblem(task({ stop: "inside" }))).toBeNull();
    expect(taskSettingsProblem(task({ stop: "past", stopPast: 50 }))).toBeNull();
    expect(taskSettingsProblem(task({ stop: "past" }))).toMatch(/stopPast must be a number above 0 and at most 50/);
    expect(taskSettingsProblem(task({ stop: "past", stopPast: 50.5 }))).toMatch(/at most 50/);
    expect(taskSettingsProblem(task({ stop: "nowhere" as FacingOp["stop"] }))).toMatch(/stop must be "inside", "edge" or "past"/);
    expect(taskSettingsProblem(task({ stopPast: -1 }))).toMatch(/stopPast must be a number, 0 or more/);
    // Only the keys asked about: a depth changed alone leaves a stop the rules refuse alone.
    expect(taskSettingsProblem(task({ stop: "past" }), ["depth"])).toBeNull();
  });
});
