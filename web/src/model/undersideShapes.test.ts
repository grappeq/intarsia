import { describe, expect, it } from "vitest";
import { allShapesOf, carried, carrying, countedIds, countedShapes, movedFound, shapeCountOf, shapesLost, shapesOf, undersideOf, withFeatures, withMatched } from "./features";
import { shapeHidden } from "./tiedLook";
import { removeModel } from "./place";
import { bare, bottomShapes, plate, pocket, project, topShapes } from "./testParts";

const both = () => [...topShapes(), ...bottomShapes()];
const idsOf = (regions: { id: number }[]) => regions.map((r) => r.id);

describe("a part's shapes of both faces in the drawing", () => {
  const design = withFeatures(bare(), 1, both(), []);

  it("are written together, the top ones as they were and the underside after them", () => {
    expect(allShapesOf(design, 1)).toHaveLength(6);
    expect(undersideOf(design, 1)).toHaveLength(3);
    // Written with only the face first up, as every project with no turn: the same shapes, to the byte.
    const topOnly = withFeatures(bare(), 1, topShapes(), []);
    expect(JSON.stringify(shapesOf(design, 1).map((r) => [r.outer, r.feature]))).toBe(JSON.stringify(shapesOf(topOnly, 1).map((r) => [r.outer, r.feature])));
  });

  it("are not among a part's shapes as the screen counts them, and are hidden from the flat drawing", () => {
    expect(shapesOf(design, 1)).toHaveLength(3);
    expect(countedShapes(design.regions)).toHaveLength(3);
    expect(shapeCountOf(design)).toBe(3);
    expect(countedIds(design, design.regions.map((r) => r.id))).toHaveLength(3);
    for (const region of undersideOf(design, 1)) expect(shapeHidden(region.feature, null, false)).toBe(true);
    for (const region of shapesOf(design, 1)) expect(shapeHidden(region.feature, null, false)).toBe(false);
  });

  it("keep their ids when written again, by key", () => {
    const again = withFeatures(design, 1, both(), []);
    expect(idsOf(allShapesOf(again, 1))).toEqual(idsOf(allShapesOf(design, 1)));
  });

  it("go with the part, and are lost with it from the steps that hold them", () => {
    const steps = [pocket("p", [3])];
    const gone = removeModel({ ...project(steps, both()) }, 1);
    expect(gone.design?.regions ?? []).toHaveLength(0);
    expect(gone.steps).toHaveLength(0);
    expect(shapesLost(project(steps, both()), 1).map((s) => s.shapes)).toEqual([[3]]);
  });

  it("are marked lost where a shape is written with none of the underside, if a step holds them, and go where none does", () => {
    const held = withFeatures(design, 1, topShapes(), [{ regionIds: [4] }]);
    expect(idsOf(undersideOf(held, 1))).toEqual([4]);
    expect(undersideOf(held, 1)[0].feature?.lost).toBe(true);
    expect(undersideOf(withFeatures(design, 1, topShapes(), []), 1)).toEqual([]);
    // A project with no turn that was never turned: no underside, nothing to keep.
    expect(undersideOf(withFeatures(bare(), 1, topShapes(), []), 1)).toEqual([]);
  });

  it("are lost where written with the underside and a shape a step holds is not found again", () => {
    const some = bottomShapes().slice(0, 2);
    const held = withFeatures(design, 1, [...topShapes(), ...some], [{ regionIds: [5] }]);
    expect(undersideOf(held, 1).find((r) => r.id === 5)?.feature?.lost).toBe(true);
  });

  it("are matched on a new file as the others are, none across faces, and a held one is lost where the new file's underside could not be had", () => {
    const matches = [0, 1, 2, null, null, null];
    const made = withMatched(design, 1, matches, topShapes(), [{ regionIds: [4] }]);
    expect(made.what.lost).toEqual([4]);
    expect(undersideOf(made.design, 1)[0].feature?.lost).toBe(true);
    expect(withMatched(design, 1, matches, topShapes(), []).what.gone).toEqual([3, 4, 5]);
    const lost = withMatched(design, 1, matches, [...topShapes(), ...bottomShapes().slice(0, 1)], [{ regionIds: [4] }]);
    expect(lost.what.lost).toEqual([4]);
  });
});

describe("carried with the part", () => {
  const before = plate();
  const design = withFeatures(bare(), 1, both(), []);

  it("lifted: the heights of the top go up and those of the underside down, as the core gives them (held by the core's own build in undersidesCore.test.ts)", () => {
    const after = plate({ lift: 1.5 });
    const moved = carried(design, before, after);
    const floors = (d: typeof design, under: boolean) => (under ? undersideOf(d, 1) : shapesOf(d, 1)).map((r) => r.feature!.floor);
    expect(floors(moved, false)).toEqual(floors(design, false).map((f) => f + 1.5));
    expect(floors(moved, true)).toEqual(floors(design, true).map((f) => f - 1.5));
    const level = (d: typeof design, under: boolean) => (under ? undersideOf(d, 1) : shapesOf(d, 1)).map((r) => r.feature!.areas ?? []);
    expect(level(moved, true)).toEqual(level(design, true));
  });

  it("moved: the outlines of both faces move alike, the heights stay", () => {
    const after = plate({ at: [13, 7] });
    const moved = carried(design, before, after);
    for (const [was, now] of allShapesOf(design, 1).map((r, i) => [r, allShapesOf(moved, 1)[i]] as const)) {
      expect(now.outer[0][0] - was.outer[0][0]).toBeCloseTo(3);
      expect(now.outer[0][1] - was.outer[0][1]).toBeCloseTo(-3);
      expect(now.feature!.floor).toBe(was.feature!.floor);
    }
  });

  it("turned a quarter in the plane: outlines of both faces turn alike about the middle of the part's box", () => {
    const after = plate({ turn: 90, at: [20, 5] });
    const moved = carried(design, before, after);
    // The middle of the box is (30, 25) before and (35, 25) after: a quarter turn about it.
    const carry = carrying(before, after)!;
    for (const region of allShapesOf(design, 1)) {
      const now = allShapesOf(moved, 1).find((r) => r.id === region.id)!;
      expect(now.outer).toEqual(carry(region).outer);
    }
    // A point 10 to the right of the middle goes 10 above the new one.
    const [[x, y]] = carry({ outer: [[40, 25]], holes: [] }).outer;
    expect([Math.round(x * 1e6) / 1e6, Math.round(y * 1e6) / 1e6]).toEqual([35, 35]);
  });

  it("found shapes are moved as they are carried, the underside's heights too", () => {
    const after = plate({ lift: 2 });
    const found = movedFound(bottomShapes(), before, after);
    expect(found.map((s) => s.feature.floor)).toEqual(bottomShapes().map((s) => s.feature.floor - 2));
  });
});
