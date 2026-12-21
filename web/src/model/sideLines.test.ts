import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { fromSideLine, heldFromFace, sideToCutLines } from "./sideLines";
import { feature, pocket, project, bottomShapes, square, topShapes, turn } from "./testParts";
import type { Design, Step } from "../core/types";

const side = (stepId: string, n: number, face: "top" | "bottom"): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: [] });
const sides = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom")];
// Ids: 0 to 2 are of the face first up, 3 to 5 of the underside (its outline, a recess, the hole right through).
const p = project([pocket("a", [1]), turn(), pocket("b", [])], [...topShapes(), ...bottomShapes()]);

/** The line of side 2, the underside's, for the steps: what is still to cut of it. */
const undersideToCut = (design: Pick<Design, "regions">, modelId: number, list: StepSide[], steps: Step[]) => sideToCutLines(design, modelId, list, steps, null).find((line) => line.key === "tocut-side2") ?? null;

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

const ROT = { top: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], front: [[1, 0, 0], [0, 0, 1], [0, -1, 0]] };
const sideOf = (stepId: string, n: number, face: StepSide["face"], rotation = ROT.top): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation });
/** A hole 5 across in the front edge: the core finds it on the front edge's page, with its key `front:`. */
const frontHole = () => ({ outer: square(10, 3, 15, 8), holes: [], feature: feature("front:hole@12.50,5.50,3.00", { kind: "hole", floor: 0, top: 10, hole: { diameter: 5, end: "flat" } }) });

describe("what is still to cut on each side", () => {
  const steps = [pocket("a", []), turn("t1"), pocket("b", []), turn("t2"), pocket("c", [])];
  const sides = [sideOf("a", 1, "top"), sideOf("t1", 2, "front", ROT.front), sideOf("b", 2, "front", ROT.front), sideOf("t2", 3, "top"), sideOf("c", 3, "top")];
  const p = project(steps, [...topShapes(), frontHole()]);
  const first = { key: "tocut", tone: "plain" as const, text: "To cut: the outline", go: { to: "shapes" as const, ids: [0] } };

  it("names a side on an edge by its edge and says what its shapes still need", () => {
    const lines = sideToCutLines(p.design!, 1, sides, steps, first);
    expect(lines[0].text).toBe("Side 2 · front edge · To cut: 1 shape");
    expect(lines[0].tone).toBe("plain");
    expect(lines[0].go).toEqual({ to: "shapes", ids: [3], side: 2 });
  });

  it("says a side that lies as an earlier one so, with what that face still has to cut", () => {
    const lines = sideToCutLines(p.design!, 1, sides, steps, first);
    expect(lines.map((line) => line.text)).toEqual(["Side 2 · front edge · To cut: 1 shape", "Side 3 · as side 1 · To cut: the outline"]);
    expect(lines[1].go).toEqual({ to: "shapes", ids: [0], side: 3 });
  });

  it("says a side lies as side 1 where the list opens with the turn and no step stands on side 1", () => {
    const opening = [sideOf("t1", 2, "front", ROT.front), sideOf("b", 2, "front", ROT.front), sideOf("t2", 3, "top"), sideOf("c", 3, "top")];
    expect(sideToCutLines(p.design!, 1, opening, steps, first).map((line) => line.text)).toEqual(["Side 2 · front edge · To cut: 1 shape", "Side 3 · as side 1 · To cut: the outline"]);
  });

  it("leaves out a side whose shapes a step holds, and one with nothing to cut", () => {
    const held = [pocket("a", []), turn("t1"), { ...pocket("b", [3]) }, turn("t2"), pocket("c", [])];
    expect(sideToCutLines(p.design!, 1, sides, held, null)).toEqual([]);
    expect(heldFromFace(p.design!, 1, "front", sides, held)).toEqual(new Set([3]));
    expect(heldFromFace(p.design!, 1, "front", sides, steps)).toEqual(new Set());
  });

  it("gives a line to each of six sides and one line for the rest", () => {
    const many = Array.from({ length: 8 }, (_, i) => sideOf(`s${i}`, i + 1, "front", ROT.front));
    const lines = sideToCutLines(p.design!, 1, many, [], first);
    expect(lines).toHaveLength(6);
    expect(lines[5]).toMatchObject({ key: "sides-more", tone: "quiet", text: "2 more sides: see the list" });
  });
});
