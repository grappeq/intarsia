// Whether shapes are picked in 3D or on the drawing: with a step of drawn shapes open, the drawing, while the choice kept stays.

import { describe, expect, it } from "vitest";
import type { Design, DesignRegion, PlacedModel, Ring, Step, StepType } from "../core/types";
import { newProject, newStep } from "./model";
import { drawnStepOpen, solidOffered, solidShown, turnSolidShown } from "./solidView";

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

  it("shows the drawing while it is open, unless 3D is asked for then; the choice kept is not read for it", () => {
    const picking = { arranging: false, hasModels: true, editSolid: false, pickSolid: true };
    expect(solidShown(picking)).toBe(true);
    expect(solidShown({ ...picking, drawnStep: true })).toBe(false);
    expect(solidShown({ ...picking, drawnStep: true, stepSolid: true })).toBe(true);
    expect(solidShown({ ...picking, pickSolid: false, drawnStep: true, stepSolid: true })).toBe(true);
    // Closed, the choice kept again.
    expect(solidShown({ ...picking, drawnStep: false, stepSolid: false })).toBe(true);
    // Editing is as it was.
    expect(solidShown({ ...picking, arranging: true, drawnStep: true })).toBe(false);
    expect(solidShown({ ...picking, arranging: true, editSolid: true, drawnStep: true })).toBe(true);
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
    const now = { hasModels: false, isBar: true, pickSolid: true };
    expect(solidShown({ ...now, arranging: true, editSolid: true })).toBe(true);
    expect(solidShown({ ...now, arranging: true, editSolid: false })).toBe(false);
    expect(solidShown({ ...now, arranging: false, editSolid: true })).toBe(false);
  });
});
