import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Feature, Step, StepType } from "../core/types";
import { newProject, newStep } from "../state/model";
import { initial, reducer } from "../state/store";
import { withShapeTakenOut } from "./levels";
import { withTie } from "./tie";
import {
  MOST_WIDTH,
  ROUNDED,
  takesWidth,
  widthCut,
  widthMost,
  widthTaken,
  widthTyped,
  widthsHeld,
  widthsOf,
  widthsProblem,
  withOwnWidthsDropped,
  withWidth,
  withWidthsPruned,
} from "./widths";

const setup = newProject().setup;
const edge = (extra: Partial<NonNullable<Feature["edge"]>> = {}): Feature => ({ model: 1, key: "e", kind: "edge", floor: 10, edge: { side: "outside", width: 1.5, angle: 45, ...extra } });
/** A step of this type tied to the model, on these shapes, with these widths typed. */
const tied = (type: StepType, regionIds: number[], widths?: Record<string, number>): Step => withTie(newStep(type, regionIds, [], setup), widths ? { widths } : {});

/** A bevel 1.5 mm wide (17), a rounding of 2 (18), a pocket (11), and a drawn square (0). */
const design: Design = {
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  regions: [
    { id: 0, outer: [], holes: [] },
    { id: 11, outer: [], holes: [], feature: { model: 1, key: "a", kind: "area", floor: 7 } },
    { id: 17, outer: [], holes: [], feature: edge() },
    { id: 18, outer: [], holes: [], feature: edge({ width: 2, angle: undefined, radius: 2 }) },
  ],
};

describe("a bevel's width typed for an edge of a chamfer", () => {
  it("is for a chamfer's edges, bevelled or rounded", () => {
    expect(takesWidth("chamfer", edge())).toBe(true);
    expect(takesWidth("chamfer", edge({ angle: undefined, radius: 2 }))).toBe(true);
    expect(takesWidth("pocket", edge())).toBe(false);
    expect(takesWidth("chamfer", { kind: "area" })).toBe(false);
    expect(takesWidth("chamfer", undefined)).toBe(false);
  });

  it("is kept to the thousandth, none where it is the part's own or taken out, and the same step where nothing changes", () => {
    const step = tied("chamfer", [17]);
    const typed = withWidth(step, 17, 2.9004, 1.5);
    expect(widthsOf(typed)).toEqual({ "17": 2.9 });
    expect(withWidth(typed, 17, 2.9, 1.5)).toBe(typed);
    expect(widthsOf(withWidth(typed, 17, 1.5, 1.5))).toEqual({});
    expect("widths" in (withWidth(typed, 17, undefined).task as { fromModel: object }).fromModel).toBe(false);
    expect(withWidth(step, 17, undefined)).toBe(step);
    // A step not tied is as it is.
    const drawn = newStep("chamfer", [0], [], setup);
    expect(withWidth(drawn, 0, 2)).toBe(drawn);
    expect(widthCut(typed, 17, { width: 1.5 })).toBe(2.9);
    expect(widthCut(step, 17, { width: 1.5 })).toBe(1.5);
  });

  it("keeps nothing that is no width, the step as it was", () => {
    const step = tied("chamfer", [17], { "17": 2 });
    for (const bad of [NaN, Infinity, -Infinity, 0, 0.0004, -1]) expect(withWidth(step, 17, bad, 1.5), String(bad)).toBe(step);
    expect(widthsOf(withWidth(step, 17, 0.0006, 1.5))).toEqual({ "17": 0.001 });
  });

  it("is at most as wide as keeps the bevel's foot above the stock's bottom, and no wider than the stock, as the core has it", () => {
    // 18 thick, from the top, at 45°: 18; 2 down: 16; at 30°, 18 · tan 30°.
    expect(widthMost(18, 0, 45, 200)).toEqual({ most: 18, by: "bottom" });
    expect(widthMost(18, 2, 45, 200)).toEqual({ most: 16, by: "bottom" });
    expect(widthMost(18, 0, 30, 200)).toEqual({ most: Math.floor(18 * Math.tan(Math.PI / 6) * 1000) / 1000, by: "bottom" });
    expect(widthMost(18, 0, 89.99, 200)).toEqual({ most: 200, by: "stock" });
    expect(widthMost(18, 20, 45, 200)).toEqual({ most: 0, by: "bottom" });
    const most = widthMost(18, 2, 45, 200);
    expect(widthTyped("16", { angle: 45 }, most)).toEqual({ width: 16 });
    expect(widthTyped("16.001", { angle: 45 }, most)).toEqual({ refused: "At most 16 mm: wider, the bevel's foot goes below the stock's bottom." });
    expect(widthTyped("201", { angle: 89.99 }, widthMost(18, 0, 89.99, 200))).toEqual({ refused: "At most 200 mm: no wider than the stock." });
    // Taken from the field: refused, and on leaving the field shows what it held.
    expect(widthTaken(tied("chamfer", [17]), 17, "17", "1.5", { angle: 45, width: 1.5 }, true, most)).toEqual({ text: "1.5", refused: "At most 16 mm: wider, the bevel's foot goes below the stock's bottom." });
    // The agent's: from the edge's own top, in the stock's thickness.
    const deep = tied("chamfer", [17], { "17": 18.001 });
    expect(widthsProblem(deep, design, 18)).toBe("The width typed for shape 17, 18.001 mm, would take its bevel's foot below the stock's bottom: type at most 18 mm.");
    expect(widthsProblem(tied("chamfer", [17], { "17": 18 }), design, 18)).toBeNull();
    expect(widthsProblem(deep, design)).toBeNull();
  });

  it("is read from a field: a number more than 0 to the thousandth, or empty for the part's; any is refused for a rounding", () => {
    expect(widthTyped("2,5", { angle: 45 })).toEqual({ width: 2.5 });
    expect(widthTyped(" ", { angle: 45 })).toEqual({ width: undefined });
    for (const bad of ["0", "0.0004", "-1", "1e1", "abc", String(MOST_WIDTH + 1)]) expect(widthTyped(bad, { angle: 45 }), bad).toEqual({ refused: "More than 0 mm, at most 100000." });
    expect(widthTyped("2", { angle: undefined })).toEqual({ refused: ROUNDED });
    // Emptied, a rounding's field is the part's again: nothing to refuse.
    expect(widthTyped("", { angle: undefined })).toEqual({ width: undefined });
  });

  it("is taken from its field once, shows the part's own for it, and on leaving puts back what was refused", () => {
    const step = tied("chamfer", [17]);
    const taken = widthTaken(step, 17, "2.9", "1.5", { angle: 45, width: 1.5 }, false);
    expect(taken.text).toBe("2.9");
    expect(widthsOf(taken.change!.step)).toEqual({ "17": 2.9 });
    // The same as it showed: nothing to do.
    expect(widthTaken(step, 17, "1.5", "1.5", { angle: 45, width: 1.5 }, false)).toEqual({ text: "1.5", refused: null });
    // The part's own typed: nothing kept, the part's shown.
    expect(widthTaken(taken.change!.step, 17, "1.5", "2.9", { angle: 45, width: 1.5 }, false)).toMatchObject({ text: "1.5", change: { width: 1.5 } });
    expect(widthTaken(step, 17, "x", "1.5", { angle: 45, width: 1.5 }, false)).toEqual({ text: "x", refused: "More than 0 mm, at most 100000." });
    expect(widthTaken(step, 17, "x", "1.5", { angle: 45, width: 1.5 }, true)).toEqual({ text: "1.5", refused: "More than 0 mm, at most 100000." });
    expect(widthTaken(step, 18, "3", "2", { angle: undefined, width: 2 }, true)).toEqual({ text: "2", refused: ROUNDED });
  });

  it("is held to the shapes the step holds and the drawing has, and goes with a shape taken out", () => {
    const step = tied("chamfer", [17, 18], { "17": 2, "18": 3 });
    expect(widthsOf(widthsHeld({ ...step, regionIds: [17] }))).toEqual({ "17": 2 });
    expect(widthsHeld(step)).toBe(step);
    expect(widthsOf(widthsHeld(step, (id) => id !== 18))).toEqual({ "17": 2 });
    const project = { ...initial.project, design, steps: [step] };
    expect(withWidthsPruned(project)).toBe(project);
    const gone = { ...project, design: { ...design, regions: design.regions.filter((r) => r.id !== 17) } };
    expect(widthsOf(withWidthsPruned(gone).steps[0])).toEqual({ "18": 3 });
    expect(widthsOf(withShapeTakenOut(step, design, 17))).toEqual({ "18": 3 });
    // Wherever a shape leaves the step: by the page's one place for it.
    const state = { ...initial, project, ready: true };
    const next = reducer(state, { type: "updateStep", id: step.id, update: (j) => ({ ...j, regionIds: [18] }) });
    expect(widthsOf(next.project.steps[0])).toEqual({ "18": 3 });
  });

  it("is refused, in a sentence, where it cannot be: another step, a shape not held, not an edge, a rounding, out of range", () => {
    expect(widthsProblem(tied("chamfer", [17], { "17": 2 }), design)).toBeNull();
    expect(widthsProblem(tied("pocket", [11], { "11": 2 }), design)).toBe("Only a chamfer takes a bevel's width typed.");
    expect(widthsProblem(tied("chamfer", [17], { "18": 2 }), design)).toBe("Shape 18 is not among the step's shapes: name it in shapeIds too.");
    expect(widthsProblem(tied("chamfer", [11], { "11": 2 }), design)).toBe("Shape 11 is not a part's edge: a width is typed for a bevelled edge only.");
    expect(widthsProblem(tied("chamfer", [18], { "18": 2 }), design)).toBe("Shape 18 is rounded: a rounding is as wide as its bit's radius, and takes no width typed.");
    expect(widthsProblem(tied("chamfer", [17], { "17": 0.0004 }), design)).toBe("The width typed for shape 17 must be a number more than 0 and at most 100000 mm.");
    expect(widthsProblem(tied("chamfer", [17], { "017": 2 }), design)).toBe('"017" is not a shape id: give each shape\'s id as a whole number, as "12".');
  });

  it("is dropped where it is the part's own, to the thousandth, as the page keeps none", () => {
    const step = tied("chamfer", [17, 18], { "17": 1.5004 });
    expect(widthsOf(withOwnWidthsDropped(step, design))).toEqual({});
    const kept = tied("chamfer", [17], { "17": 2 });
    expect(withOwnWidthsDropped(kept, design)).toBe(kept);
  });
});
