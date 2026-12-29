// How the reader's answers are made into a part's faces, with a reader that
// is made up: what the real one gives was checked on parts it made itself,
// and is in the fixtures of faces.test.ts.

import { describe, expect, it } from "vitest";
import type { Mesh, OcctKernel, ShapeHandle } from "occt-wasm";
import pkg from "../../package.json";
import { facesOfBody, FREE_FORM, groupsOf, looksAgainst, readStep } from "./readStep";

const h = (n: number) => n as ShapeHandle;

/**
 * A body of three faces, by hash 11, 12 and 13: a floor, a hole's wall and a spline; and a mesh whose groups give them in the order
 * 12, 11, 13, with 2, 4 and 1 triangles, and a fourth group of hash 99, which no face of the body has. Edges: 11 and 12 share one,
 * the wall's seam lies on it twice, 12 and 13 share one.
 */
function reader(): { k: OcctKernel; mesh: Mesh } {
  const faces = new Map([
    [11, { kind: "plane", data: { kind: "plane", normal: { x: 0, y: 0, z: 1 } }, orientation: "reversed", area: 100 }],
    [12, { kind: "cylinder", data: { kind: "cylinder", radius: 3, axis: { x: 0, y: 0, z: 1 }, location: { x: 15, y: 20, z: 0 } }, orientation: "reversed", area: 50, uv: { uMin: 0, uMax: Math.PI } }],
    [13, { kind: "bspline", data: { kind: "bspline" }, orientation: "forward", area: 7 }],
  ]);
  const of = (face: ShapeHandle) => faces.get(face as number)!;
  const k = {
    getSubShapes: () => [...faces.keys()].map(h),
    hashCode: (face: ShapeHandle) => face as number,
    edgeToFaceMap: () => [500, 2, 11, 12, 501, 2, 12, 12, 502, 2, 12, 13],
    surfaceType: (face: ShapeHandle) => of(face).kind,
    surfaceData: (face: ShapeHandle) => of(face).data,
    shapeOrientation: (face: ShapeHandle) => of(face).orientation,
    getSurfaceArea: (face: ShapeHandle) => of(face).area,
    uvBounds: (face: ShapeHandle) => ({ vMin: 0, vMax: 1, ...of(face).uv }),
  } as unknown as OcctKernel;
  // Starts and counts in entries of the indices, three to a triangle.
  // Normals that say nothing: the face's orientation is taken.
  const mesh = { faceGroups: new Int32Array([0, 6, 12, 6, 12, 11, 18, 3, 13, 21, 3, 99]), faceCount: 4, indices: new Uint32Array(24), positions: new Float32Array(3), normals: new Float32Array(3) } as unknown as Mesh;
  return { k, mesh };
}

describe("the faces of a body, from the reader's mesh and faces", () => {
  it("come in the order of the mesh's groups, with their runs of triangles counted from the body's first", () => {
    const { k, mesh } = reader();
    const faces = facesOfBody(k, h(1), mesh, 100, 0)!;
    expect(faces.map((face) => [face.kind, face.first, face.count])).toEqual([
      ["cylinder", 100, 2],
      ["plane", 102, 4],
      ["other", 106, 1],
      ["other", 107, 1],
    ]);
  });

  it("give each surface's numbers, how far round a round face goes, and which way it looks", () => {
    const { k, mesh } = reader();
    const [wall, floor, spline, unknown] = facesOfBody(k, h(1), mesh, 0, 0)!;
    expect(wall).toMatchObject({ reversed: true, axis: [0, 0, 1], at: [15, 20, 0], radius: 3, sweep: Math.PI, area: 50 });
    expect(floor).toMatchObject({ reversed: true, normal: [0, 0, 1], area: 100 });
    expect(floor.sweep).toBeUndefined();
    expect(spline).toEqual({ kind: "other", first: 6, count: 1, reversed: false, area: 7, meets: [0] });
    // A group the body's faces do not have: a face all the same, of which nothing is known.
    expect(unknown).toEqual({ kind: "other", first: 7, count: 1, reversed: false, area: 0, meets: [] });
  });

  it("say which faces each meets by an edge, both ways, never itself, counted from the body's first face", () => {
    const { k, mesh } = reader();
    const faces = facesOfBody(k, h(1), mesh, 0, 10)!;
    expect(faces.map((face) => face.meets)).toEqual([[11, 12], [10], [10], []]);
  });
});

describe("the reader's face groups, for the version it is held to", () => {
  const mesh = (groups: number[], triangles: number) => ({ faceGroups: new Int32Array(groups), faceCount: groups.length / 3, indices: new Uint32Array(triangles * 3) });

  it("are runs of triangles in entries of the mesh's indices, three to a triangle, in occt-wasm 5.18.6", () => {
    // A version raised is to have its groups checked again: see readerName.ts.
    expect(pkg.dependencies["occt-wasm"]).toBe("5.18.6");
    expect(groupsOf(mesh([0, 6, 11, 6, 12, 12], 6))).toEqual([
      { start: 0, count: 2, hash: 11 },
      { start: 2, count: 4, hash: 12 },
    ]);
  });

  it("are not taken when they are in triangles, or do not cover the mesh one after the other: no fractions are handed on", () => {
    // In triangles: 2 and 4 are no whole number of triangles in entries of the indices.
    expect(groupsOf(mesh([0, 2, 11, 2, 4, 12], 6))).toBeNull();
    // In triangles by chance in threes: they cover a third of the indices.
    expect(groupsOf(mesh([0, 3, 11, 3, 3, 12], 6))).toBeNull();
    // A gap, an overlap, too few.
    expect(groupsOf(mesh([0, 6, 11, 9, 9, 12], 6))).toBeNull();
    expect(groupsOf(mesh([0, 9, 11, 6, 12, 12], 6))).toBeNull();
    expect(groupsOf(mesh([0, 6, 11], 6))).toBeNull();
  });

  it("leave out a group with no triangle, which the core would refuse", () => {
    expect(groupsOf(mesh([0, 6, 11, 6, 0, 13, 6, 12, 12], 6))).toEqual([
      { start: 0, count: 2, hash: 11 },
      { start: 2, count: 4, hash: 12 },
    ]);
  });

  it("leave a body's faces out, and the part's with them, where they are not so", () => {
    const { k } = reader();
    const bad = { faceGroups: new Int32Array([0, 2, 12]), faceCount: 1, indices: new Uint32Array(6), positions: new Float32Array(3), normals: new Float32Array(3) } as unknown as Mesh;
    expect(facesOfBody(k, h(1), bad, 0, 0)).toBeNull();
  });
});

describe("which way a face looks, told from the mesh's normals", () => {
  /** One triangle of three corners at the points, each with the normal given. */
  const mesh = (points: number[][], normal: number[]) => ({ positions: new Float32Array(points.flat()), normals: new Float32Array(points.flatMap(() => normal)), indices: new Uint32Array([0, 1, 2]) });
  const ring = [
    [18, 20, 0],
    [15, 23, 0],
    [12, 20, 1],
  ];
  const cylinder = { kind: "cylinder" as const, axis: [0, 0, 1] as [number, number, number], at: [15, 20, 0] as [number, number, number], radius: 3 };

  it("says a hole's wall looks against its surface's normal, whatever the face's orientation says, as of a mirrored part", () => {
    // The mesh's normals look in, towards the axis: a hole.
    const inward = (p: number[]) => [15 - p[0], 20 - p[1], 0];
    const hole = { positions: new Float32Array(ring.flat()), normals: new Float32Array(ring.flatMap(inward)), indices: new Uint32Array([0, 1, 2]) };
    expect(looksAgainst(cylinder, hole, 0, 1, false)).toBe(true);
    expect(looksAgainst(cylinder, hole, 0, 1, true)).toBe(true);
    const outward = { ...hole, normals: new Float32Array(ring.flatMap((p) => inward(p).map((v) => -v))) };
    expect(looksAgainst(cylinder, outward, 0, 1, true)).toBe(false);
  });

  it("against a plane's normal, a sphere's centre and a torus's tube, and by the face's orientation where the mesh says nothing", () => {
    const floor = mesh(ring, [0, 0, 1]);
    expect(looksAgainst({ kind: "plane", normal: [0, 0, 1] }, floor, 0, 1, true)).toBe(false);
    expect(looksAgainst({ kind: "plane", normal: [0, 0, -1] }, floor, 0, 1, false)).toBe(true);
    // A dome of radius 6 round (0, 0, 0), its normals out.
    const dome = mesh([[6, 0, 0], [0, 6, 0], [0, 0, 6]], [0, 0, 0]);
    dome.normals.set([1, 0, 0, 0, 1, 0, 0, 0, 1]);
    expect(looksAgainst({ kind: "sphere", at: [0, 0, 0], radius: 6 }, dome, 0, 1, true)).toBe(false);
    // A torus of radius 6 and tube 2 round the z axis: at its inside, (4, 0, 0), the normal out of the tube looks towards the axis.
    const inside = mesh([[4, 0, 0], [0, 4, 0], [-4, 0, 0]], [0, 0, 0]);
    inside.normals.set([-1, 0, 0, 0, -1, 0, 1, 0, 0]);
    expect(looksAgainst({ kind: "torus", axis: [0, 0, 1], at: [0, 0, 0], radius: 6, minor: 2 }, inside, 0, 1, true)).toBe(false);
    expect(looksAgainst({ kind: "other" }, floor, 0, 1, true)).toBe(true);
    expect(looksAgainst({ kind: "plane", normal: [0, 0, 1] }, mesh(ring, [0, 0, 0]), 0, 1, true)).toBe(true);
  });
});

/** A file of so many bodies of so many faces each, for a reader that keeps what it is asked to mesh. A face in `bad` cannot be meshed by itself. */
function filed(bodies: number, faces: number, bad: number[] = []) {
  const meshed: number[] = [];
  const facesOf = (solid: number) => Array.from({ length: faces }, (_, i) => h(solid * 100 + i));
  const solids = Array.from({ length: bodies }, (_, i) => h(i + 1));
  const k = {
    importStep: () => h(0),
    subShapeCount: () => bodies,
    getSubShapes: (shape: ShapeHandle, kind: string) => {
      if (kind === "solid") return solids;
      if (shape === 0) return solids.flatMap(facesOf);
      return facesOf(shape === 0 ? 1 : shape);
    },
    surfaceType: () => "plane",
    meshShape: (shape: ShapeHandle) => {
      meshed.push(shape);
      if (bad.includes(shape)) throw new Error("no triangles of this one");
      return { positions: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 1]), normals: new Float32Array(9), indices: new Uint32Array([0, 1, 2]) };
    },
  } as unknown as OcctKernel;
  return { k, meshed };
}

describe("how far a file's reading is", () => {
  const options = { deflection: 0.01, angle: 0.1 };

  it("is said face by face, of the faces of all the bodies, each body after its faces", () => {
    const { k, meshed } = filed(2, 2);
    const told: [number, number][] = [];
    readStep(k, new ArrayBuffer(0), options, (done, total) => told.push([done, total]));
    expect(told).toEqual([[1, 4], [2, 4], [3, 4], [4, 4]]);
    // A single body is the shape itself, and two are its solids.
    expect(meshed).toEqual([100, 101, 1, 200, 201, 2]);
  });

  it("passes over a face that cannot be meshed by itself, and counts it", () => {
    const { k } = filed(2, 2, [101]);
    const told: number[] = [];
    const part = readStep(k, new ArrayBuffer(0), options, (done) => told.push(done));
    expect(told).toEqual([1, 2, 3, 4]);
    expect(part.triangles.length).toBe(18);
  });

  it("counts a free-form face for many plain ones", () => {
    const { k } = filed(1, 2);
    const plain = k.surfaceType.bind(k);
    k.surfaceType = (face) => (face === h(101) ? "bspline" : plain(face));
    const told: [number, number][] = [];
    readStep(k, new ArrayBuffer(0), options, (done, total) => told.push([done, total]));
    expect(told).toEqual([[1, 1 + FREE_FORM], [1 + FREE_FORM, 1 + FREE_FORM]]);
  });

  it("meshes no face by itself when nobody is to be told", () => {
    const { k, meshed } = filed(2, 2);
    readStep(k, new ArrayBuffer(0), options);
    expect(meshed).toEqual([1, 2]);
  });
});
