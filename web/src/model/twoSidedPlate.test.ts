import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { withFeatures } from "./features";
import { fromOtherSides } from "./otherSides";
import { fromSideLine, sideToCutLines } from "./sideLines";
import { bare, pocket, turn } from "./testParts";
import { twoSidedPlate } from "./twoSidedPlate";

const side = (stepId: string, n: number, face: StepSide["face"]): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: [] });
const sides = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom")];
const design = withFeatures(bare(), 1, twoSidedPlate(), []);

describe("the plate cut from both sides", () => {
  it("brings up a recess and 2 holes from side 2: the face and the through hole are not counted", () => {
    const from = fromOtherSides(design, 1, sides)!;
    expect(from.text).toBe("From side 2: a recess and 2 holes");
    expect(from.counts).toEqual({ recess: 1, hole: 2, edge: 0, slope: 0 });
  });

  it("says 2 recesses with a second level, and none with the recess gone", () => {
    const shapes = twoSidedPlate();
    const outline = shapes[5].feature!;
    const extra = { key: "bottom:area@30.00,30.00,5.00", floor: 5, outer: shapes[5].outer };
    const two = withFeatures(bare(), 1, shapes.map((s, i) => (i === 5 ? { ...s, feature: { ...outline, areas: [...outline.areas!, extra] } } : s)), []);
    expect(fromOtherSides(two, 1, sides)!.text).toBe("From side 2: 2 recesses and 2 holes");
    const none = withFeatures(bare(), 1, shapes.map((s, i) => (i === 5 ? { ...s, feature: { ...outline, areas: outline.areas!.filter((a) => a.floor !== 7) } } : s)), []);
    expect(fromOtherSides(none, 1, sides)!.text).toBe("From side 2: 2 holes");
  });

  it("lights the shapes only side 2 brings up, with the outline that keeps the recess", () => {
    const line = fromSideLine(design, 1, sides)!;
    expect(line.go).toEqual({ to: "shapes", ids: [8, 10, 5], side: 2 });
  });

  it("counts what is still to cut of side 2", () => {
    const steps = [pocket("a", []), turn(), pocket("b", [])];
    expect(sideToCutLines(design, 1, sides, steps, null)[0]!.text).toBe("Side 2 · To cut: the outline and 3 shapes");
    expect(sideToCutLines(design, 1, sides, [pocket("a", []), turn(), pocket("b", [5])], null)[0]!.text).toBe("Side 2 · To cut: 3 shapes");
  });
});
