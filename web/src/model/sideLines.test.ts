import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { fromSideLine, undersideToCut } from "./sideLines";
import { pocket, project, bottomShapes, topShapes, turn } from "./testParts";

const side = (stepId: string, n: number, face: "top" | "bottom"): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: [] });
const sides = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom")];
// Ids: 0 to 2 are of the face first up, 3 to 5 of the underside (its outline, a recess, the hole right through).
const p = project([pocket("a", [1]), turn(), pocket("b", [])], [...topShapes(), ...bottomShapes()]);

describe("what is still to cut of the underside", () => {
  it("is said for the side, the outline and the shapes no step holds", () => {
    const line = undersideToCut(p.design!, 1, sides, p.steps)!;
    expect(line.text).toBe("Side 2 · To cut: the outline and 2 shapes");
    expect(line.tone).toBe("plain");
    expect(line.go).toEqual({ to: "shapes", ids: [3, 4, 5], side: 2 });
  });

  it("leaves out what a step holds, and says the outline alone in its own words", () => {
    const held = [pocket("a", [1]), turn(), pocket("b", [4, 5])];
    expect(undersideToCut(p.design!, 1, sides, held)!.text).toBe("Side 2 · Outline not cut yet");
    const heldAll = [pocket("a", [1]), turn(), pocket("b", [3, 4, 5])];
    expect(undersideToCut(p.design!, 1, sides, heldAll)).toBeNull();
    const outlineHeld = [pocket("b", [3])];
    expect(undersideToCut(p.design!, 1, sides, outlineHeld)!.text).toBe("Side 2 · To cut: 2 shapes");
  });

  it("does not count a shape a step of the first side holds: that step waits and cuts nothing of it", () => {
    const waiting = [pocket("a", [4]), turn(), pocket("b", [])];
    expect(undersideToCut(p.design!, 1, sides, waiting)!.text).toBe("Side 2 · To cut: the outline and 2 shapes");
  });

  it("counts a recess as held where a pocket of side 2 holds the outline that keeps it", () => {
    const rec = { ...p.design!.regions[4] };
    const withAreas = { regions: p.design!.regions.map((r) => (r.id === 3 ? { ...r, feature: { ...r.feature!, areas: [{ key: "area@9.00,15.00,4.00", outer: r.outer, top: 12, floor: 8 }] } } : r)) };
    expect(rec.feature!.key).toBe("bottom:area@9.00,15.00,4.00");
    const all = [pocket("a", []), turn(), pocket("b", [3])];
    expect(undersideToCut(withAreas, 1, sides, all)!.text).toBe("Side 2 · To cut: 1 shape");
    const picked = pocket("b", [3]) as unknown as { task: { fromModel: { levels?: Record<string, string[]> } } };
    picked.task.fromModel.levels = { "3": ["area@other"] };
    expect(undersideToCut(withAreas, 1, sides, [pocket("a", []), turn(), picked as never])!.text).toBe("Side 2 · To cut: 2 shapes");
  });

  it("is none for a list that brings no underside up, and for a part with none", () => {
    expect(undersideToCut(p.design!, 1, [side("a", 1, "top")], p.steps)).toBeNull();
    expect(undersideToCut(project([], topShapes()).design!, 1, sides, [])).toBeNull();
  });
});

describe("what the other side brings up", () => {
  it("is a plain line that leads to those shapes on that side", () => {
    const line = fromSideLine(p.design!, 1, sides)!;
    expect(line.text).toBe("From side 2: a recess");
    expect(line.tone).toBe("plain");
    expect(line.go).toEqual({ to: "shapes", ids: [4], side: 2 });
  });

  it("is none with no turn", () => {
    expect(fromSideLine(p.design!, 1, [])).toBeNull();
  });
});
