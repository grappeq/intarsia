import { describe, expect, it } from "vitest";
import { faceOfShape } from "./shapeFaces";
import { flipsOf, flipsKey, isFirstLie, pointLying, regionLying, regionsLying, shownLying, tagLying, type Size } from "./lying";
import { bottomShapes, project, topShapes } from "./testParts";

const ABOUT_Y = [[-1, 0, 0], [0, 1, 0], [0, 0, -1]];
const ABOUT_X = [[1, 0, 0], [0, -1, 0], [0, 0, -1]];
const FIRST = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
const SIZE: Size = [70, 50, 12];

describe("how the material lies", () => {
  it("reads the flips of a turn over from the core's rotation", () => {
    expect(flipsOf(ABOUT_Y)).toEqual([-1, 1, -1]);
    expect(flipsOf(ABOUT_X)).toEqual([1, -1, -1]);
    expect(flipsOf(FIRST)).toEqual([1, 1, 1]);
    expect(isFirstLie(flipsOf(FIRST))).toBe(true);
    expect(flipsKey(flipsOf(FIRST))).toBe("");
    expect(flipsKey(flipsOf(ABOUT_Y))).toBe("-1,1,-1");
  });

  it("gives none for what is no flip of axes", () => {
    expect(flipsOf([[0, 1, 0], [-1, 0, 0], [0, 0, 1]])).toBeNull();
    expect(flipsOf([])).toBeNull();
    expect(flipsOf(undefined)).toBeNull();
    expect(flipsOf([[1, 0, 0], [0, 1, 0]])).toBeNull();
  });

  it("puts a point where the core's point_as_lying does: w - x, y, t - z about Y", () => {
    expect(pointLying([-1, 1, -1], SIZE, [10, 20, 3])).toEqual([60, 20, 9]);
    expect(pointLying([1, -1, -1], SIZE, [10, 20, 3])).toEqual([10, 30, 9]);
  });
});

describe("the parts as the material lies", () => {
  const part = { id: 1, triangles: Float32Array.from([0, 0, 0, 10, 0, 0, 0, 5, 0]), at: [10, 20, 2] as [number, number, number] };

  it("is the same for the first lie", () => {
    expect(shownLying([part], null, SIZE)).toEqual([part]);
    expect(shownLying([part], [1, 1, 1], SIZE)).toEqual([part]);
  });

  it("takes the part's place into its triangles and turns them, the part then at the origin", () => {
    const [turned] = shownLying([part], [-1, 1, -1], SIZE);
    expect(turned.at).toEqual([0, 0, 0]);
    expect([...turned.triangles]).toEqual([60, 20, 10, 50, 20, 10, 60, 25, 10]);
  });

  it("keeps a triangle's winding: a turn over is no mirror", () => {
    const [turned] = shownLying([part], [-1, 1, -1], SIZE);
    // A rotation: the normal turns with the points, so its z flips with the part's.
    const normalZ = (t: ArrayLike<number>) => (t[3] - t[0]) * (t[7] - t[1]) - (t[4] - t[1]) * (t[6] - t[0]);
    expect(Math.sign(normalZ(part.triangles))).toBe(-Math.sign(normalZ(turned.triangles)));
  });
});

describe("the shapes as the material lies", () => {
  const design = project([], [...topShapes(), ...bottomShapes()]).design!;

  it("are those of the face up only, the first lie's untouched", () => {
    const top = regionsLying(design.regions, "top", null, SIZE);
    expect(top).toHaveLength(3);
    expect(top.every((r) => faceOfShape(r.feature) === "top")).toBe(true);
    expect(top[0]).toBe(design.regions[0]);
  });

  it("are the same list where nothing is of another face", () => {
    const only = design.regions.slice(0, 3);
    expect(regionsLying(only, "top", null, SIZE)).toBe(only);
  });

  it("are the underside's, turned in the plan, their heights as they are", () => {
    const under = regionsLying(design.regions, "bottom", [-1, 1, -1], SIZE);
    expect(under).toHaveLength(3);
    const recess = under.find((r) => r.feature!.key.startsWith("bottom:area"))!;
    // 14..24 along x lies at 70 - 24 .. 70 - 14; the ring winds the way it did.
    const xs = recess.outer.map((p) => p[0]);
    expect(Math.min(...xs)).toBe(46);
    expect(Math.max(...xs)).toBe(56);
    expect(recess.feature!.floor).toBe(8);
    const area = (ring: number[][]) => ring.reduce((sum, p, i) => sum + (p[0] * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * p[1]) / 2, 0);
    const original = design.regions.find((r) => r.id === recess.id)!;
    expect(Math.sign(area(recess.outer))).toBe(Math.sign(area(original.outer)));
  });

  it("turn the areas an outline keeps", () => {
    const lonely = { outer: [[0, 0], [10, 0], [10, 10]] as [number, number][], holes: [], feature: { model: 1, key: "k", kind: "outline" as const, floor: 0, areas: [{ outer: [[0, 0], [4, 0], [4, 4]] as [number, number][], floor: 1 }] } };
    const turned = regionLying(lonely, [-1, 1, -1], SIZE);
    expect(turned.feature.areas![0].outer.map((p) => p[0]).sort((a, b) => a - b)).toEqual([66, 66, 70]);
  });

  it("move a number tag in the plan only", () => {
    const tag = { id: 3, label: "3", x: 10, y: 20, z: 5, room: 2 };
    expect(tagLying(tag, null, SIZE)).toBe(tag);
    expect(tagLying(tag, [-1, 1, -1], SIZE)).toEqual({ ...tag, x: 60 });
  });
});
