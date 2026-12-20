import { describe, expect, it } from "vitest";
import type { FoundShape, StepSide } from "../core/types";
import { noteMarks } from "./notes";
import { countsWords, fromOtherSides, seenOnlyFrom } from "./otherSides";
import { bare, bottomShapes, feature, square, topShapes } from "./testParts";
import { withFeatures } from "./features";

const side = (stepId: string, n: number, face: StepSide["face"]): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: [] });
const sides = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom")];
const blind = (x: number, key: string): FoundShape => ({ outer: square(x, 20, x + 3, 23), holes: [], feature: feature(key, { kind: "hole", floor: 5, top: 12, hole: { diameter: 3, end: "flat" } }) });

describe("what the other side brings up", () => {
  const more = [...bottomShapes(), blind(30, "bottom:hole@1.00,2.00,3.00"), blind(40, "bottom:hole@4.00,5.00,6.00")];
  const design = withFeatures(bare(), 1, [...topShapes(), ...more], []);

  it("is counted by kind, a hole both faces see not among them", () => {
    expect(seenOnlyFrom(design, 1, "bottom")).toEqual({ recess: 1, hole: 2, edge: 0, slope: 0 });
    // The pocket of the top is something only the top sees; the through hole is seen from both.
    expect(seenOnlyFrom(design, 1, "top")).toEqual({ recess: 1, hole: 0, edge: 0, slope: 0 });
  });

  it("counts a recess of the underside that lies right under the top's pocket, and a blind hole under a through hole's place", () => {
    const under: FoundShape[] = [
      { outer: square(20, 18, 40, 32), holes: [], feature: feature("bottom:area@20.00,15.00,4.00", { top: 12, floor: 8 }) },
      { outer: square(14, 14, 18, 18), holes: [], feature: feature("bottom:hole@16.00,16.00,10.00", { kind: "hole", floor: 5, top: 12, hole: { diameter: 4, end: "flat" } }) },
      topShapes()[2],
    ];
    const d = withFeatures(bare(), 1, [...topShapes(), ...under.map((s, i) => (i === 2 ? bottomShapes()[2] : s))], []);
    expect(seenOnlyFrom(d, 1, "bottom")).toEqual({ recess: 1, hole: 1, edge: 0, slope: 0 });
  });

  it("is said as a short line", () => {
    expect(fromOtherSides(design, 1, sides)).toEqual({ sides: [2], face: "bottom", counts: { recess: 1, hole: 2, edge: 0, slope: 0 }, text: "From side 2: a recess and 2 holes" });
  });

  it("says each kind, one as a, in order", () => {
    expect(countsWords({ recess: 1, hole: 0, edge: 0, slope: 0 })).toBe("a recess");
    expect(countsWords({ recess: 2, hole: 1, edge: 0, slope: 1 })).toBe("2 recesses, a hole and a slope");
    expect(countsWords({ recess: 0, hole: 0, edge: 3, slope: 0 })).toBe("3 edges");
    expect(countsWords({ recess: 0, hole: 0, edge: 0, slope: 0 })).toBe("");
  });

  it("is none where no side brings the underside up, or it shows nothing more, or the part has none", () => {
    expect(fromOtherSides(design, 1, [side("a", 1, "top")])).toBeNull();
    expect(fromOtherSides(design, 1, [])).toBeNull();
    expect(fromOtherSides(withFeatures(bare(), 1, topShapes(), []), 1, sides)).toBeNull();
    const same = withFeatures(bare(), 1, [...topShapes(), ...[bottomShapes()[0], bottomShapes()[2]]], []);
    expect(fromOtherSides(same, 1, sides)).toBeNull();
  });

  it("does not count a lost shape, the outline or a plain edge", () => {
    const plain: FoundShape = { outer: square(1, 1, 2, 2), holes: [], feature: feature("bottom:edge@1.00,1.00,1.00", { kind: "edge", edge: { side: "outside", width: 0 } }) };
    const lost: FoundShape = { ...blind(30, "bottom:hole@7.00,8.00,9.00"), feature: { ...blind(30, "k").feature, key: "bottom:hole@7.00,8.00,9.00", lost: true } };
    const d = { regions: withFeatures(bare(), 1, [...topShapes(), ...bottomShapes(), plain], []).regions.concat([{ id: 99, outer: lost.outer, holes: [], feature: lost.feature }]) };
    expect(seenOnlyFrom(d, 1, "bottom")).toEqual({ recess: 1, hole: 0, edge: 0, slope: 0 });
  });
});

describe("the marks of what is not reached", () => {
  const notes = ["1257 mm² of the part's faces are not reached from above.", "The round hole at (5, 6) is not cut from above: it opens downward."];
  it("are warnings with no turn, and none where a turn brings the underside up: the plain line says it", () => {
    const plain = noteMarks(notes);
    expect(plain.map((m) => m.text)).toEqual(["1257 mm² not reached", "1 hole not reached"]);
    expect(plain.every((m) => !m.quiet)).toBe(true);
    const turned = noteMarks(notes, true);
    expect(turned).toEqual([]);
  });
  it("leave any other mark as it is", () => {
    const other = ["Its faces do not fit its triangles, so they were set aside."];
    expect(noteMarks(other, true)).toEqual(noteMarks(other));
  });
});
