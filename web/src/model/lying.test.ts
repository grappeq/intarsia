import { describe, expect, it } from "vitest";
import { faceOfShape } from "./shapeFaces";
import { isFirstLie, lieKey, lieOf, pointLying, regionLying, regionsLying, shapesFrame, shownLying, tagLying, type Size } from "./lying";
import { ARROW_MOVES, moved, FIRST_LIE } from "./lie";
import type { DesignRegion } from "../core/types";
import { faceTable, type PartPick } from "./pickFace";
import type { PartFace } from "./reader";
import { stretchPoints } from "./stretch";
import { bottomShapes, project, topShapes } from "./testParts";

/** What each of the material's axes does in a turn over: 1 where it stays, -1 where it is turned end for end; as the rotation. */
type Flips = [1 | -1, 1 | -1, 1 | -1];
const diag = (f: Flips) => [[f[0], 0, 0], [0, f[1], 0], [0, 0, f[2]]];

const ABOUT_Y = [[-1, 0, 0], [0, 1, 0], [0, 0, -1]];
const ABOUT_X = [[1, 0, 0], [0, -1, 0], [0, 0, -1]];
const FIRST = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
const SIZE: Size = [70, 50, 12];

describe("how the material lies", () => {
  it("reads the lie from the core's rotation: the whole rotation, a quarter spin too", () => {
    expect(lieOf(ABOUT_Y)).toEqual(ABOUT_Y);
    expect(lieOf(ABOUT_X)).toEqual(ABOUT_X);
    expect(lieOf(FIRST)).toEqual(FIRST);
    expect(isFirstLie(lieOf(FIRST))).toBe(true);
    expect(lieKey(lieOf(FIRST))).toBe("");
    expect(lieKey(lieOf(ABOUT_Y))).toBe("-1,0,0,0,1,0,0,0,-1");
    const spun = [[0, -1, 0], [1, 0, 0], [0, 0, 1]];
    expect(lieOf(spun)).toEqual(spun);
    expect(isFirstLie(lieOf(spun))).toBe(false);
  });

  it("gives none for what is no lie", () => {
    expect(lieOf([[0, 1, 0], [1, 0, 0], [0, 0, 1]])).toBeNull();
    expect(lieOf([])).toBeNull();
    expect(lieOf(undefined)).toBeNull();
    expect(lieOf([[1, 0, 0], [0, 1, 0]])).toBeNull();
    // A mirror, not a turn.
    expect(lieOf([[1, 0, 0], [0, 1, 0], [0, 0, -1]])).toBeNull();
  });

  it("puts a point where the core's point_as_lying does: w - x, y, t - z about Y", () => {
    expect(pointLying(diag([-1, 1, -1]), SIZE, [10, 20, 3])).toEqual([60, 20, 9]);
    expect(pointLying(diag([1, -1, -1]), SIZE, [10, 20, 3])).toEqual([10, 30, 9]);
  });
});

describe("the parts as the material lies", () => {
  const part = { id: 1, triangles: Float32Array.from([0, 0, 0, 10, 0, 0, 0, 5, 0]), at: [10, 20, 2] as [number, number, number] };

  it("is the same for the first lie", () => {
    expect(shownLying([part], null, SIZE)).toEqual([part]);
    expect(shownLying([part], diag([1, 1, 1]), SIZE)).toEqual([part]);
  });

  it("takes the part's place into its triangles and turns them, the part then at the origin", () => {
    const [turned] = shownLying([part], diag([-1, 1, -1]), SIZE);
    expect(turned.at).toEqual([0, 0, 0]);
    expect([...turned.triangles]).toEqual([60, 20, 10, 50, 20, 10, 60, 25, 10]);
  });

  it("keeps a triangle's winding: a turn over is no mirror", () => {
    const [turned] = shownLying([part], diag([-1, 1, -1]), SIZE);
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
    const under = regionsLying(design.regions, "bottom", diag([-1, 1, -1]), SIZE);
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
    const turned = regionLying(lonely, diag([-1, 1, -1]), SIZE);
    expect(turned.feature.areas![0].outer.map((p) => p[0]).sort((a, b) => a - b)).toEqual([66, 66, 70]);
  });

  it("move a number tag in the plan only", () => {
    const tag = { id: 3, label: "3", x: 10, y: 20, z: 5, room: 2 };
    expect(tagLying(tag, "top", null, SIZE)).toBe(tag);
    expect(tagLying(tag, "bottom", diag([-1, 1, -1]), SIZE)).toEqual({ ...tag, x: 60 });
  });
});

describe("the material spun on the bed, or stood on an edge", () => {
  const SPUN = moved(FIRST_LIE, ARROW_MOVES.spinLeft);
  const FRONT_UP = moved(FIRST_LIE, ARROW_MOVES.tipAway);

  it("puts a point where the core's point_as_lying does for any lie: h - y, x, z for a quarter spin left", () => {
    expect(pointLying(SPUN, SIZE, [10, 20, 3])).toEqual([30, 10, 3]);
    // Stood on its front edge: x, z, then the depth as the height, from the other end.
    expect(pointLying(FRONT_UP, SIZE, [10, 20, 3])).toEqual([10, 3, 30]);
  });

  it("turns the parts with the material in a quarter spin, the part's winding kept", () => {
    const part = { id: 1, triangles: Float32Array.from([0, 0, 0, 10, 0, 0, 0, 5, 0]), at: [10, 20, 2] as [number, number, number] };
    const [turned] = shownLying([part], SPUN, SIZE);
    expect([...turned.triangles]).toEqual([30, 10, 2, 30, 20, 2, 25, 10, 2]);
    const normalZ = (t: ArrayLike<number>) => (t[3] - t[0]) * (t[7] - t[1]) - (t[4] - t[1]) * (t[6] - t[0]);
    expect(Math.sign(normalZ(turned.triangles))).toBe(Math.sign(normalZ(part.triangles)));
  });

  it("turns the shapes of the face first up in the plan, their ring winding as it did", () => {
    const region = { id: 1, layer: 1, outer: [[0, 0], [10, 0], [10, 5]] as [number, number][], holes: [], feature: { model: 1, key: "k", kind: "outline" as const, floor: 0, areas: [] } } as DesignRegion;
    const [spun] = regionsLying([region], "top", SPUN, SIZE);
    expect(spun.outer).toEqual([[50, 0], [50, 10], [45, 10]]);
    const wound = (ring: number[][]) => Math.sign(ring.reduce((sum, p, i) => sum + (p[0] * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * p[1]) / 2, 0));
    expect(wound(spun.outer)).toBe(wound(region.outer));
    expect(tagLying({ id: 1, label: "1", x: 10, y: 20, z: 0, room: 0 }, "top", SPUN, SIZE)).toMatchObject({ x: 30, y: 10 });
  });

  it("lays the shapes of an edge by the spin after the quarter turn that brought it up, on that edge's page", () => {
    // The front edge's page is 70 wide, 12 deep (the thickness) and 50 thick; with the edge up and no spin its shapes lie as they are.
    expect(shapesFrame("front", FRONT_UP, SIZE)).toEqual({ frame: null, none: false });
    const spun = moved(FRONT_UP, ARROW_MOVES.spinLeft);
    const { frame, none } = shapesFrame("front", spun, SIZE);
    expect(none).toBe(false);
    expect(frame!.size).toEqual([70, 12, 50]);
    // A quarter spin left of the page: h - y, x with the page's own depth.
    expect(pointLying(frame!.lie, frame!.size, [10, 4, 0]).slice(0, 2)).toEqual([8, 10]);
    const region = { id: 1, layer: 1, outer: [[0, 0], [10, 0], [10, 5]] as [number, number][], holes: [], feature: { model: 1, key: "front:k", kind: "outline" as const, floor: 0, areas: [] } } as DesignRegion;
    expect(regionsLying([region], "front", spun, SIZE)[0].outer).toEqual([[12, 0], [12, 10], [7, 10]]);
  });

  it("shows no shapes of a face that is not the one up", () => {
    expect(shapesFrame("front", SPUN, SIZE)).toEqual({ frame: null, none: true });
    const region = { id: 1, layer: 1, outer: [[0, 0], [10, 0], [10, 5]] as [number, number][], holes: [], feature: { model: 1, key: "front:k", kind: "outline" as const, floor: 0, areas: [] } } as DesignRegion;
    expect(regionsLying([region], "front", SPUN, SIZE)).toEqual([]);
  });
});

describe("a bevel along part of a rim as the material lies", () => {
  const rim: [number, number][] = [[0, 0], [60, 0], [60, 40], [0, 40]];
  const edge = (from: number, to: number): DesignRegion => ({
    id: 3,
    layer: 1,
    outer: rim.map(([x, y]) => [x, y]),
    holes: [],
    feature: { model: 1, key: "edge@front", kind: "edge", floor: 4, top: 6, edge: { side: "outside", width: 2, angle: 45, along: { from, to } } },
  });
  const sizeOf: Size = [60, 40, 8];
  const stretch = (region: DesignRegion) => stretchPoints(region.outer, region.feature!.edge!.along!);
  const key = (points: readonly (readonly number[])[]) => points.map((p) => p.map((v) => Math.round(v * 1e6) / 1e6).join(",")).sort();

  it("keeps the stretch's points, turned, for a turn about X, about Y and both", () => {
    for (const flips of [[1, -1, -1], [-1, 1, -1], [-1, -1, 1]] as Flips[]) {
      for (const [from, to] of [[0, 1], [0, 1.5], [0.25, 2], [3, 1], [2.5, 0.5], [3.5, 3.75], [1, 0]]) {
        const before = edge(from, to);
        const after = regionLying(before, diag(flips), sizeOf);
        const expected = stretchPoints(before.outer, before.feature!.edge!.along!).map(([x, y]) => [flips[0] > 0 ? x : 60 - x, flips[1] > 0 ? y : 40 - y]);
        expect(key(stretch(after)), JSON.stringify({ flips, from, to })).toEqual(key(expected));
      }
    }
  });

  it("keeps the points of a stretch across the closing edge of a ring of seven, in order, for a turn about X", () => {
    const ring: [number, number][] = [[0, 0], [20, 0], [40, 0], [60, 0], [60, 20], [60, 40], [0, 40]];
    const before: DesignRegion = { ...edge(0, 1), outer: ring, holes: [] };
    for (const [from, to] of [[5.5, 1.5], [6, 0.5], [4.25, 2], [6.5, 6.75]]) {
      const region: DesignRegion = { ...before, feature: { ...before.feature!, edge: { ...before.feature!.edge!, along: { from, to } } } };
      const after = regionLying(region, diag([1, -1, -1]), sizeOf);
      // The ring is turned and reversed, the stretch runs forward along it: the same points, the other way round.
      const expected = stretchPoints(ring, { from, to }).map(([x, y]) => [x, 40 - y]).reverse();
      const got = stretch(after);
      expect(got.length, JSON.stringify({ from, to })).toBe(expected.length);
      got.forEach((p, i) => {
        expect(p[0], JSON.stringify({ from, to, i })).toBeCloseTo(expected[i][0], 6);
        expect(p[1], JSON.stringify({ from, to, i })).toBeCloseTo(expected[i][1], 6);
      });
    }
  });

  it("turns the holes of such a shape with it and leaves the stretch to the outer ring", () => {
    const hole: [number, number][] = [[10, 10], [20, 10], [20, 20], [10, 20]];
    const region: DesignRegion = { ...edge(0.25, 2), holes: [hole] };
    const after = regionLying(region, diag([1, -1, -1]), sizeOf);
    expect(after.holes).toHaveLength(1);
    expect(after.holes[0].map((p) => [...p]).sort()).toEqual(hole.map(([x, y]) => [x, 40 - y]).sort());
    expect(after.feature!.edge!.along).toEqual({ from: 1, to: 2.75 });
  });

  it("leaves the places as they are where the ring is not turned round, and the first lie alone", () => {
    expect(regionLying(edge(0, 1.5), diag([-1, -1, 1]), sizeOf).feature!.edge!.along).toEqual({ from: 0, to: 1.5 });
    expect(regionsLying([edge(0, 1)], "top", null, sizeOf)[0].feature!.edge!.along).toEqual({ from: 0, to: 1 });
  });

  it("turns the places about X by n - 1 - place, the ends swapped", () => {
    expect(regionLying(edge(0, 1), diag([1, -1, -1]), sizeOf).feature!.edge!.along).toEqual({ from: 2, to: 3 });
    expect(regionLying(edge(0, 1.5), diag([1, -1, -1]), sizeOf).feature!.edge!.along).toEqual({ from: 1.5, to: 3 });
    expect(regionLying(edge(3.5, 0.5), diag([1, -1, -1]), sizeOf).feature!.edge!.along).toEqual({ from: 2.5, to: 3.5 });
  });

  /** A plate 60 by 40, 8 thick, its front edge bevelled from 4 up to 6, laid as `flips`: its faces and its shapes, as the 3D view has them. */
  function plate(flips: Flips): { pick: PartPick; names: string[] } {
    type P3 = [number, number, number];
    // The plate as the side that sees it lies: its plan turned as the material is, its heights as they are (the face up stays up).
    const at = ([x, y, z]: P3): P3 => [flips[0] > 0 ? x : 60 - x, flips[1] > 0 ? y : 40 - y, z];
    const mirrored = flips[0] * flips[1] < 0;
    const faces: { name: string; out: P3; tris: P3[][] }[] = [
      { name: "top", out: [0, 0, 1], tris: [[[2, 2, 6], [58, 2, 6], [58, 38, 6]], [[2, 2, 6], [58, 38, 6], [2, 38, 6]]] },
      { name: "bevel", out: [0, -1, 1], tris: [[[0, 0, 4], [60, 0, 4], [60, 2, 6]], [[0, 0, 4], [60, 2, 6], [0, 2, 6]]] },
      { name: "front", out: [0, -1, 0], tris: [[[0, 0, 0], [60, 0, 0], [60, 0, 4]], [[0, 0, 0], [60, 0, 4], [0, 0, 4]]] },
    ];
    const mesh: number[] = [];
    const list: PartFace[] = [];
    const names: string[] = [];
    for (const face of faces) {
      const first = mesh.length / 9;
      for (const t of face.tris) {
        const [a, b, c] = t.map(at);
        mesh.push(...a, ...(mirrored ? c : b), ...(mirrored ? b : c));
        names.push(face.name);
      }
      const out = at(face.out);
      const origin = at([0, 0, 0]);
      list.push({ kind: "plane", first, count: face.tris.length, reversed: false, area: 1, meets: [], normal: [out[0] - origin[0], out[1] - origin[1], face.out[2]] });
    }
    const outline = regionLying({ id: 1, layer: 1, outer: rim.map(([x, y]) => [x, y] as [number, number]), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: [] } } as DesignRegion, diag(flips), sizeOf);
    const bevel = regionLying(edge(0, 1), diag(flips), sizeOf);
    return { pick: { mesh: new Float32Array(mesh), at: [0, 0, 0], faces: list, regions: [outline, bevel], thickness: 8 }, names };
  }

  it("is picked as the edge shape, not with a reason, for a plate laid as after each turn", () => {
    for (const flips of [[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]] as Flips[]) {
      const { pick, names } = plate(flips);
      const table = faceTable(pick);
      const bevelTriangle = names.indexOf("bevel");
      expect(table.aims[table.of[bevelTriangle]], JSON.stringify(flips)).toEqual({ target: { shape: 3 } });
    }
  });
});

describe("the shapes at a slant", () => {
  const shape = (key: string | null) => ({ id: 1, outer: [[1, 2], [3, 2], [3, 4]] as [number, number][], holes: [], ...(key === null ? {} : { feature: { model: 1, key, kind: "pocket", floor: 1 } as never }) });

  it("are those of the angle, not turned: no drawn shape and none of a face or of another angle", () => {
    const own = shape("a30:area@1.00,2.00,3.00");
    const all = [shape(null), shape("area@1.00,2.00,3.00"), shape("a60:area@1.00,2.00,3.00"), own];
    expect(regionsLying(all, "a30", null, [70, 44, 30])).toEqual([own]);
    const tag = { id: 1, label: "1", x: 4, y: 5, z: 6, room: 0 };
    expect(tagLying(tag, "a30", null, [70, 44, 30])).toBe(tag);
  });
});
