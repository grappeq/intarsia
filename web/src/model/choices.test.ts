import { describe, expect, it } from "vitest";
import type { Design, Project, Step } from "../core/types";
import { INLAYS_FOR_DRAWN, hasPart, inlaysGreyed, newJobHint, onlyPartShapes, needsStockCheck, pointsToStockCheck, stockAtActions, stockAtStep, stepNoteHead } from "./choices";

const region = (id: number, part = false) => ({ id, outer: [], holes: [], ...(part ? { feature: { model: 1, key: "k", kind: "area", floor: 1 } } : {}) });
const drawing = (regions: ReturnType<typeof region>[], models = false) => ({ regions, ...(models ? { models: [{ id: 1 }] } : {}) }) as unknown as Design;

describe("after a part is in: what the choices say", () => {
  it("has the stock with no shapes say to add a drawing or a part", () => {
    expect(newJobHint(drawing([]), [])).toBe("The stock has no shapes yet. Add a drawing or a part, draw shapes under Edit, or face the whole stock.");
  });

  it("says where a part is: click the part's shapes, and what each operation takes", () => {
    const design = drawing([region(1, true)], true);
    expect(hasPart(design)).toBe(true);
    expect(newJobHint(design, [])).toBe("Click the part where it is to be cut: a level for a Pocket, double-click for the whole part, the outside for a Contour, round holes for Drilling. Shift adds, Ctrl takes away. Shift-drag in the drawing picks all in a box.");
  });

  it("says as before where there is no part, and what is selected once something is", () => {
    expect(newJobHint(drawing([region(1)]), [])).toBe("Click shapes in the drawing, then choose what to make from them. A shape that has an inlay opens it; Shift-click selects it instead, for an operation. Shift-drag picks all in a box.");
    expect(newJobHint(drawing([region(1)], true), [1])).toBe("1 shape selected. Choose what to make from it:");
    expect(newJobHint(drawing([region(1), region(2)]), [1, 2])).toBe("2 shapes selected. Choose what to make from them:");
  });

  it("greys the two inlay buttons where only a part's shapes are selected, and says why", () => {
    const design = drawing([region(1, true), region(2, true), region(3)], true);
    expect(onlyPartShapes(design, [1, 2])).toBe(true);
    expect(inlaysGreyed(design, [1, 2], 0)).toBe(true);
    expect(INLAYS_FOR_DRAWN).toBe("Inlays are for drawn shapes: draw over the part to inlay it.");
  });

  it("leaves them as they were otherwise: drawn shapes, a mix, nothing selected, a shape that has an inlay", () => {
    const design = drawing([region(1, true), region(3)], true);
    expect(inlaysGreyed(design, [3], 0)).toBe(false);
    expect(onlyPartShapes(design, [1, 3])).toBe(false);
    expect(inlaysGreyed(design, [1, 3], 0)).toBe(false);
    expect(onlyPartShapes(design, [])).toBe(false);
    expect(inlaysGreyed(design, [], 0)).toBe(true);
    expect(inlaysGreyed(design, [3], 1)).toBe(true);
  });
});

function withPart(steps: Partial<Step>[]): Project {
  const sq = (id: number, x: number, y: number, size: number, feature?: object) => ({ id, outer: [[x, y], [x + size, y], [x + size, y + size], [x, y + size]], holes: [], ...(feature ? { feature } : {}) });
  return {
    steps: steps.map((s) => ({ regionIds: [], task: { type: "pocket" }, ...s })),
    design: { width: 100, scale: 1, regions: [sq(1, 0, 0, 10), sq(2, 55, 55, 5), sq(3, 52, 52, 4, { model: 1, key: "k", kind: "area", floor: 1 })], models: [{ id: 1, at: [50, 50], size: [20, 20, 12] }] },
  } as unknown as Project;
}

describe("which steps' own cards say they are not checked against the part", () => {
  it("is a step with depths from a part", () => {
    const p = withPart([{ id: "a", regionIds: [3], task: { type: "pocket", fromModel: {} } as never }]);
    expect(needsStockCheck(p, "a")).toBe(true);
  });

  it("is a drawn step whose shapes lie over a part's box, and not one whose shapes lie clear of it", () => {
    const p = withPart([{ id: "over", regionIds: [2] }, { id: "clear", regionIds: [1] }, { id: "none", regionIds: [] }]);
    expect(needsStockCheck(p, "over")).toBe(true);
    expect(needsStockCheck(p, "clear")).toBe(false);
    expect(needsStockCheck(p, "none")).toBe(false);
  });

  it("is a Facing of the whole stock, and one whose margin or tool reaches over a part's box", () => {
    const facing = (id: string, over: object, regionIds: number[] = [1]) => ({ id, regionIds, task: { type: "facing", margin: 0, toolId: "t", stop: "inside", ...over } as never });
    const p = {
      ...withPart([
        facing("whole", {}, []),
        facing("inside", {}),
        facing("margin", { margin: 41 }),
        facing("short", { margin: 39 }),
        facing("tool", { margin: 39, stop: undefined }),
        facing("past", { margin: 35, stop: "past", stopPast: 4 }),
      ]),
      tools: [{ id: "t", diameter: 4 }] as never,
    };
    // The shape ends 40 mm short of the part's box, each way.
    expect(needsStockCheck(p, "whole")).toBe(true);
    expect(needsStockCheck(p, "inside")).toBe(false);
    expect(needsStockCheck(p, "margin")).toBe(true);
    expect(needsStockCheck(p, "short")).toBe(false);
    expect(needsStockCheck(p, "tool")).toBe(true);
    expect(needsStockCheck(p, "past")).toBe(true);
    expect(needsStockCheck({ ...p, design: { ...p.design!, models: [] } }, "whole")).toBe(false);
  });

  it("is not a turning step, whose own card is of the list and says what it finds against the part", () => {
    const p = withPart([
      { id: "lathe", regionIds: [], task: { type: "lathe" } as never },
      { id: "off", regionIds: [], task: { type: "part_off" } as never },
    ]);
    expect(needsStockCheck(p, "lathe")).toBe(false);
    expect(needsStockCheck(p, "off")).toBe(false);
  });

  it("is not a step whose file was shown out of the list, which has the list's check on its card", () => {
    const p = withPart([{ id: "over", regionIds: [2] }, { id: "clear", regionIds: [1] }]);
    expect(pointsToStockCheck(p, "over", undefined)).toBe(true);
    expect(pointsToStockCheck(p, "over", { fromList: false })).toBe(true);
    expect(pointsToStockCheck(p, "over", { fromList: true, against: [{ model: 1 }] })).toBe(false);
    expect(pointsToStockCheck(p, "clear", {})).toBe(false);
  });

  it("is such a step all the same where the check was not made against a part", () => {
    const p = withPart([{ id: "over", regionIds: [2] }, { id: "clear", regionIds: [1] }]);
    // Higher than the stock, no room, its file missing: the list's step has nothing of the part.
    expect(pointsToStockCheck(p, "over", { fromList: true, against: [] })).toBe(true);
    expect(pointsToStockCheck(p, "over", { fromList: true })).toBe(true);
    expect(pointsToStockCheck(p, "clear", { fromList: true, against: [] })).toBe(false);
    const turning = { ...p, steps: [{ id: "l", regionIds: [], task: { type: "lathe", model: 1 } }] } as unknown as typeof p;
    expect(pointsToStockCheck(turning, "l", { fromList: true, against: [] })).toBe(true);
    expect(pointsToStockCheck(turning, "l", { fromList: true, against: [{ model: 1 }] })).toBe(false);
  });

  it("is no step of a project without a part, nor one that is not there", () => {
    const p = withPart([{ id: "over", regionIds: [2] }]);
    expect(needsStockCheck({ ...p, design: { ...p.design!, models: [] } }, "over")).toBe(false);
    expect(needsStockCheck(p, "gone")).toBe(false);
  });
});

describe("see Stock, step by step, from a step's own card", () => {
  const project = { steps: [{ id: "a" }, { id: "b" }, { id: "c" }] } as unknown as Project;

  it("finds the step in the worked-out list by its id, not by its place in the project", () => {
    // The list leaves out "a" (suppressed away): "c" is its second entry.
    const timeline = { project, result: { steps: [{ stepId: "b" }, { stepId: "c" }] } };
    expect(stockAtStep(timeline, project, "c")).toEqual({ work: false, at: 2 });
    expect(stockAtStep(timeline, project, "b")).toEqual({ work: false, at: 1 });
    // One the list does not have: the end of it.
    expect(stockAtStep(timeline, project, "a")).toEqual({ work: false, at: 2 });
  });

  it("works the stock out first where it is not worked out, or is of another project than the one now", () => {
    expect(stockAtStep(null, project, "b")).toEqual({ work: true, at: 2 });
    expect(stockAtStep({ project, result: null }, project, "c")).toEqual({ work: true, at: 3 });
    expect(stockAtStep({ project: { ...project }, result: { steps: [{ stepId: "b" }] } }, project, "b")).toEqual({ work: true, at: 2 });
  });

  it("shows the stock at the point", () => {
    expect(stockAtActions(2)).toEqual([{ type: "setTimelineAt", at: 2 }, { type: "setStage", stage: "timeline" }]);
  });
});

describe("the note above the stock", () => {
  it("is as it was where the project has no part, and short where it has", () => {
    expect(stepNoteHead(1, 3, "Pocket", false)).toBe('Step 1 of 3: the stock after "Pocket".');
    expect(stepNoteHead(1, 1, "Pocket", true)).toBe('Step 1 of 1: after "Pocket".');
  });
});
