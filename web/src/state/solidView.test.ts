// Whether shapes are picked in 3D or on the drawing: with a step of drawn shapes open, the drawing, while the choice kept stays.

import { describe, expect, it } from "vitest";
import type { Design, DesignRegion, PlacedModel, Ring, Step, StepType } from "../core/types";
import { newProject, newStep } from "./model";
import { drawnStepOpen, editNeedsDrawing, pickedOnPart, solidOffered, solidShown, turnSolidShown, viewChoice } from "./solidView";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const bracket: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const outline: DesignRegion = { id: 1, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } };
const drawn: DesignRegion = { id: 3, layer: 0, outer: square(150, 10, 190, 40), holes: [] };
const design: Design = {
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
  regions: [drawn, outline],
  models: [bracket],
};
const step = (type: StepType, regionIds: number[]): Step => newStep(type, regionIds, [], newProject("x").setup);

describe("a step open whose shapes the 3D view does not show", () => {
  it("is one of drawn shapes, or of a kind that takes no part's shapes", () => {
    expect(drawnStepOpen(undefined, design)).toBe(false);
    expect(drawnStepOpen(step("pocket", [3]), design)).toBe(true);
    expect(drawnStepOpen(step("pocket", [1]), design)).toBe(false);
    // An operation with no shapes yet may take the part's.
    expect(drawnStepOpen(step("contour", []), design)).toBe(false);
    expect(drawnStepOpen(step("vcarve", []), design)).toBe(true);
    expect(drawnStepOpen(step("facing", [1]), design)).toBe(true);
  });

  it("is none that turns a part as it cuts, and none in a drawing with a part's shapes alone", () => {
    for (const type of ["lathe", "grooves", "part_off"] as const) expect(drawnStepOpen(step(type, []), design)).toBe(false);
    const partAlone = { ...design, regions: [outline] };
    for (const type of ["facing", "vcarve", "lathe"] as const) expect(drawnStepOpen(step(type, []), partAlone)).toBe(false);
  });

  it("shows the drawing while it is open, unless 3D is asked for then; the choice made is not read for it", () => {
    const picking = { arranging: false, hasModels: true, choice: {} };
    expect(solidShown(picking)).toBe(true);
    expect(solidShown({ ...picking, drawnStep: true })).toBe(false);
    expect(solidShown({ ...picking, drawnStep: true, stepSolid: true })).toBe(true);
    expect(solidShown({ ...picking, choice: { pick: false }, drawnStep: true, stepSolid: true })).toBe(true);
    // Closed, the choice made again.
    expect(solidShown({ ...picking, drawnStep: false, stepSolid: false })).toBe(true);
    // Editing has no step open.
    expect(solidShown({ ...picking, arranging: true, drawnStep: true })).toBe(true);
    expect(solidShown({ ...picking, arranging: true, choice: { edit: false }, drawnStep: true })).toBe(false);
  });
});

describe("the 3D view while a turn is open", () => {
  it("is on by default where there is a part, and off without one", () => {
    expect(turnSolidShown(true)).toBe(true);
    expect(turnSolidShown(false)).toBe(false);
    expect(turnSolidShown(false, true)).toBe(false);
  });

  it("follows the choice made while the turn is open", () => {
    expect(turnSolidShown(true, false)).toBe(false);
    expect(turnSolidShown(true, true)).toBe(true);
  });
});

describe("3D for a bar with no part", () => {
  it("is offered while a bar on the axis is edited, and never for a board with none", () => {
    expect(solidOffered({ arranging: true, hasModels: false, isBar: true })).toBe(true);
    expect(solidOffered({ arranging: true, hasModels: false, isBar: false })).toBe(false);
    expect(solidOffered({ arranging: false, hasModels: false, isBar: true })).toBe(false);
    expect(solidOffered({ arranging: false, hasModels: true })).toBe(true);
  });
  it("is shown as asked for while editing, and left for the drawing on leaving it", () => {
    const now = { hasModels: false, isBar: true };
    expect(solidShown({ ...now, arranging: true, choice: {} })).toBe(false);
    expect(solidShown({ ...now, arranging: true, choice: { edit: true } })).toBe(true);
    expect(solidShown({ ...now, arranging: false, choice: { edit: true } })).toBe(false);
  });
});

describe("what is done while editing that only the drawing shows", () => {
  const now = { arranging: true, drawTool: false, selection: [] as number[], parts: 0 };
  it("is a drawing tool taken up, or drawn shapes alone selected", () => {
    expect(editNeedsDrawing(now, design)).toBe(false);
    expect(editNeedsDrawing({ ...now, drawTool: true }, design)).toBe(true);
    expect(editNeedsDrawing({ ...now, selection: [3] }, design)).toBe(true);
    expect(editNeedsDrawing({ ...now, selection: [1] }, design)).toBe(false);
    expect(editNeedsDrawing({ ...now, selection: [3], parts: 1 }, design)).toBe(false);
    expect(editNeedsDrawing({ ...now, arranging: false, selection: [3], drawTool: true }, design)).toBe(false);
  });
  it("is nothing without a part, so that one brought in later opens in 3D", () => {
    expect(editNeedsDrawing({ ...now, drawTool: true, selection: [3] }, { ...design, models: [] })).toBe(false);
  });
});

describe("a step picked on the part in 3D alone", () => {
  it("is grooves, and a lathe profile on picked faces but not one all round", () => {
    const lathe = step("lathe", []).task;
    expect(pickedOnPart(step("grooves", []).task)).toBe(true);
    expect(pickedOnPart(lathe)).toBe(false);
    expect(pickedOnPart({ ...lathe, faces: { moves: "along", picked: [] } } as typeof lathe)).toBe(true);
    expect(pickedOnPart(step("pocket", []).task)).toBe(false);
    expect(pickedOnPart(undefined)).toBe(false);
  });
});

describe("placing tabs", () => {
  it("is on the drawing, whatever was chosen, and 3D is back when it ends", () => {
    const picking = { arranging: false, hasModels: true, choice: { pick: true } };
    expect(solidShown({ ...picking, placing: true })).toBe(false);
    expect(solidShown({ ...picking, placing: false })).toBe(true);
  });
});

describe("the choice of 3D or the drawing", () => {
  it("is of the project open alone: another opens in 3D, and so does the first when it is opened again", () => {
    viewChoice.set("a", { pick: false });
    viewChoice.set("a", { edit: false });
    expect(viewChoice.of("a")).toEqual({ pick: false, edit: false });
    expect(viewChoice.of("b")).toEqual({});
    viewChoice.opened("a");
    expect(viewChoice.of("a")).toEqual({ pick: false, edit: false });
    viewChoice.opened("b");
    expect(viewChoice.of("a")).toEqual({});
  });
});
