// What each face of a part is picked as in the 3D view, on a made-up stepped block: a high level and a low one with a wall between,
// a round hole in the low one, a bevel along one top edge, an overhang and the underside. Made in the part's own frame as it
// stands, its file being that frame stood back, and placed as the core places a part: moved, lifted, turned about Z.

import { describe, expect, it } from "vitest";
import type { DesignRegion, FlatArea, PlacedModel, Ring } from "../core/types";
import { aimAt, aimOffered, aimPassed, aimPointed, aimWords, bandAt, edgeAt, sameTarget, faceAction, faceAt, nothingClicked, RIM_CLICK, RIM_MOST, RIM_PIXELS, rimReach, rimReachAt, rimGrid, tableCache, faceTable, facesFit, facesOfMesh, offered, REASONS, targetPicked, trianglesOf, wholeAction, type Aim, type FaceTable, type PartPick } from "./pickFace";
import { givingWay } from "./tiedLook";
import { pickAction } from "./turnRings";
import { counted } from "../util/counted";
import { solidShown } from "../state/solidView";
import type { PartFace } from "./reader";
import { TURN } from "./turn";

type P3 = [number, number, number];
const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];

/** A face as the block is made of it, in the frame the part stands in: its triangles wound to look out of the part. */
interface Made {
  name: string;
  kind: PartFace["kind"];
  out: P3 | ((p: P3) => P3);
  normal?: P3;
  axis?: P3;
  at?: P3;
  reversed?: boolean;
  tris: P3[][];
}
const sub = (a: P3, b: P3): P3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a: P3, b: P3): P3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a: P3, b: P3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
/** A triangle wound to look `out`. */
function tri(a: P3, b: P3, c: P3, out: P3): P3[] {
  return dot(cross(sub(b, a), sub(c, a)), out) >= 0 ? [a, b, c] : [a, c, b];
}
const quad = (a: P3, b: P3, c: P3, d: P3, out: P3): P3[][] => [tri(a, b, c, out), tri(a, c, d, out)];
const flat = (x0: number, y0: number, x1: number, y1: number, z: number, out: P3) => quad([x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z], out);

const R = 3;
const ring8 = (z: number): P3[] => Array.from({ length: 8 }, (_, k) => [30 + R * Math.cos((k * Math.PI) / 4), 10 + R * Math.sin((k * Math.PI) / 4), z]);

/** The block: 40 by 20, high (10) on the left half, low (6) on the right, a hole 6 wide and 4 deep in the low half at (30, 10). */
function block(): Made[] {
  const up: P3 = [0, 0, 1];
  const top = ring8(6);
  const floor = ring8(2);
  return [
    { name: "top", kind: "plane", out: up, normal: up, tris: flat(1, 0, 20, 20, 10, up) },
    { name: "bevel", kind: "plane", out: [-1, 0, 1], normal: [-Math.SQRT1_2, 0, Math.SQRT1_2], tris: quad([0, 0, 9], [1, 0, 10], [1, 20, 10], [0, 20, 9], [-1, 0, 1]) },
    { name: "outer", kind: "plane", out: [-1, 0, 0], normal: [-1, 0, 0], tris: quad([0, 0, 0], [0, 20, 0], [0, 20, 9], [0, 0, 9], [-1, 0, 0]) },
    { name: "front", kind: "plane", out: [0, -1, 0], normal: [0, -1, 0], tris: quad([1, 0, 0], [20, 0, 0], [20, 0, 10], [1, 0, 10], [0, -1, 0]) },
    { name: "step", kind: "plane", out: [1, 0, 0], normal: [1, 0, 0], tris: quad([20, 0, 6], [20, 20, 6], [20, 20, 10], [20, 0, 10], [1, 0, 0]) },
    // The low floor round the hole, in four strips.
    { name: "low", kind: "plane", out: up, normal: up, tris: [...flat(20, 0, 26, 20, 6, up), ...flat(34, 0, 40, 20, 6, up), ...flat(26, 0, 34, 6, 6, up), ...flat(26, 14, 34, 20, 6, up)] },
    {
      name: "wall",
      kind: "cylinder",
      out: (p) => [30 - p[0], 10 - p[1], 0],
      axis: up,
      at: [30, 10, 0],
      reversed: true,
      tris: top.flatMap((a, k) => quad(a, top[(k + 1) % 8], floor[(k + 1) % 8], floor[k], [30 - (a[0] + top[(k + 1) % 8][0]) / 2, 10 - (a[1] + top[(k + 1) % 8][1]) / 2, 0])),
    },
    { name: "bottom of hole", kind: "plane", out: up, normal: up, tris: floor.slice(1, 7).map((b, k) => tri(floor[0], b, floor[k + 2], up)) },
    // A small shelf looking down under the high half's edge, and a ledge at no level.
    { name: "overhang", kind: "plane", out: [0, 0, -1], normal: [0, 0, -1], tris: flat(5, 5, 8, 8, 4, [0, 0, -1]) },
    { name: "ledge", kind: "plane", out: up, normal: up, tris: flat(10, 12, 12, 14, 8, up) },
    { name: "underside", kind: "plane", out: [0, 0, -1], normal: [0, 0, -1], tris: flat(0, 0, 40, 20, 0, [0, 0, -1]) },
  ];
}

const A10: FlatArea = { key: "area@high", outer: square(0, 0, 20, 20), floor: 10 };
const A6: FlatArea = { key: "area@low", outer: square(20, 0, 40, 20), floor: 6, top: 10 };
/** The block's shapes as the drawing has them, in the frame it stands in: the outline with two levels, the hole, the bevel's edge. */
function shapes(): DesignRegion[] {
  return [
    { id: 1, layer: 1, outer: square(0, 0, 40, 20), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: [A10, A6] } },
    { id: 2, layer: 1, outer: ring8(0).map(([x, y]) => [x, y]), holes: [], feature: { model: 1, key: "area@hole", kind: "area", floor: 2, top: 6, hole: { diameter: 6, end: "flat" } } },
    { id: 3, layer: 1, outer: square(0, 0, 1, 20), holes: [], feature: { model: 1, key: "edge@0", kind: "edge", floor: 9, top: 10, edge: { side: "outside", width: 1, angle: 45 } } },
  ];
}

const UNSTAND: Record<PlacedModel["up"], (p: P3) => P3> = {
  "+z": (p) => p,
  "-z": ([x, y, z]) => [x, -y, -z],
  "+y": ([x, y, z]) => [x, z, -y],
  "-y": ([x, y, z]) => [x, -z, y],
  "+x": ([x, y, z]) => [z, y, -x],
  "-x": ([x, y, z]) => [-z, y, x],
};

/**
 * The block as the view would have it, placed so: its mesh at the stock's corner, where that lies, its faces, its file's triangles
 * (the block stood back to the file's axes), and its shapes placed as the part is.
 */
function placed(place: { up?: PlacedModel["up"]; turn?: number; at?: [number, number]; lift?: number; inward?: boolean; thickness?: number } = {}): { pick: PartPick; names: string[] } {
  const up = place.up ?? "+z";
  const turn = ((place.turn ?? 0) * Math.PI) / 180;
  const [sin, cos] = [Math.sin(turn), Math.cos(turn)];
  const turned = ([x, y, z]: P3): P3 => [x * cos - y * sin, x * sin + y * cos, z];
  const box = [[0, 0], [40, 0], [40, 20], [0, 20]].map(([x, y]) => turned([x, y, 0]));
  const corner = [Math.min(...box.map((p) => p[0])), Math.min(...box.map((p) => p[1]))];
  const atCorner = (p: P3): P3 => {
    const t = turned(p);
    return [t[0] - corner[0], t[1] - corner[1], t[2]];
  };
  const [ax, ay] = place.at ?? [0, 0];
  const lift = place.lift ?? 0;
  const inStock = (p: [number, number]): [number, number] => {
    const t = atCorner([p[0], p[1], 0]);
    return [t[0] + ax, t[1] + ay];
  };
  const made = block();
  const mesh: number[] = [];
  const file: number[] = [];
  const faces: PartFace[] = [];
  const names: string[] = [];
  for (const face of made) {
    const first = mesh.length / 9;
    for (const t of face.tris) {
      const wound = place.inward ? [t[0], t[2], t[1]] : t;
      for (const p of wound) {
        mesh.push(...atCorner(p));
        file.push(...UNSTAND[up](p));
      }
      names.push(face.name);
    }
    const toFile = (v: P3 | undefined) => (v ? UNSTAND[up](v) : undefined);
    faces.push({ kind: face.kind, first, count: face.tris.length, reversed: face.reversed ?? false, area: 1, meets: [], ...(face.normal ? { normal: toFile(face.normal) } : {}), ...(face.axis ? { axis: toFile(face.axis) } : {}), ...(face.at ? { at: toFile(face.at) } : {}) });
  }
  // A check of the made-up frames: standing the file's triangles gives the block back.
  const stood = TURN[up]({ x: file[0], y: file[1], z: file[2] });
  expect([stood.x, stood.y, stood.z]).toEqual(made[0].tris[0][0]);
  const regions = shapes().map((region) => ({
    ...region,
    outer: region.outer.map(inStock),
    feature: {
      ...region.feature!,
      floor: region.feature!.floor + lift,
      ...(region.feature!.top !== undefined ? { top: region.feature!.top + lift } : {}),
      ...(region.feature!.areas ? { areas: region.feature!.areas.map((a) => ({ ...a, outer: a.outer.map(inStock), floor: a.floor + lift, ...(a.top !== undefined ? { top: a.top + lift } : {}) })) } : {}),
    },
  }));
  return { pick: { mesh: new Float32Array(mesh), at: [ax, ay, lift], faces, file: new Float32Array(file), regions, thickness: (place.thickness ?? 12) + lift }, names };
}

/** What each made face is picked as, by its name: one aim for the whole of it. */
function byFace(table: FaceTable, names: string[]): Record<string, Aim> {
  const out: Record<string, Aim> = {};
  names.forEach((name, i) => (out[name] ??= table.aims[table.of[i]]));
  return out;
}

const EXPECTED: Record<string, Aim> = {
  top: { target: { shape: 1, key: "area@high" } },
  bevel: { target: { shape: 3 } },
  outer: { target: { shape: 1 } },
  front: { target: { shape: 1 } },
  step: { target: { shape: 1, key: "area@low" } },
  low: { target: { shape: 1, key: "area@low" } },
  wall: { target: { shape: 2 } },
  "bottom of hole": { target: { shape: 2 } },
  overhang: { reason: REASONS.unreachable },
  ledge: { reason: REASONS.noLevel },
  underside: { reason: REASONS.underside },
};

describe("what a face of a part is picked as", () => {
  it("by the table: a level's floor, the wall at its foot, the hole's wall and floor, the bevel's edge, the outer wall, and none with why", () => {
    const { pick, names } = placed();
    expect(byFace(faceTable(pick), names)).toEqual(EXPECTED);
  });

  it("is the same with the part moved and lifted, turned about Z, and stood on another side", () => {
    for (const place of [{ at: [55, 30] as [number, number], lift: 2 }, { turn: 90, at: [10, 5] as [number, number] }, { turn: 33 }, { up: "+y" as const, turn: 180 }, { up: "-x" as const, turn: 270, lift: 1 }]) {
      const { pick, names } = placed(place);
      expect(byFace(faceTable(pick), names), JSON.stringify(place)).toEqual(EXPECTED);
    }
  });

  it("goes by the faces' own surfaces where the triangles are wound the other way", () => {
    const { pick, names } = placed({ inward: true, turn: 90 });
    expect(byFace(faceTable(pick), names)).toEqual(EXPECTED);
  });

  it("at the stock's surface is nothing to clear", () => {
    const { pick, names } = placed({ thickness: 10 });
    expect(byFace(faceTable(pick), names).top).toEqual({ reason: REASONS.nothingAbove });
  });

  it("of a part whose levels have no keys yet is no level, and says so", () => {
    const { pick, names } = placed();
    const regions = pick.regions.map((r) => (r.id === 1 ? { ...r, feature: { ...r.feature!, areas: r.feature!.areas!.map(({ key: _key, ...a }) => a) } } : r));
    expect(byFace(faceTable({ ...pick, regions }), names).low).toEqual({ reason: REASONS.unnamed });
  });

  it("of a part read without faces is told from its triangles alone", () => {
    const { pick, names } = placed();
    const aims = byFace(faceTable({ ...pick, faces: undefined, file: undefined }), names);
    for (const name of ["top", "step", "low", "outer", "bevel", "bottom of hole", "underside"]) expect(aims[name], name).toEqual(EXPECTED[name]);
  });

  it("where one flat face lies on two levels, is each level where the pointer is", () => {
    const left: FlatArea = { key: "area@left", outer: square(0, 0, 10, 10), floor: 6 };
    const right: FlatArea = { key: "area@right", outer: square(10, 0, 20, 10), floor: 6 };
    const up: P3 = [0, 0, 1];
    const tris = [tri([0, 0, 6], [10, 0, 6], [0, 10, 6], up), tri([20, 0, 6], [20, 10, 6], [10, 10, 6], up)];
    const pick: PartPick = {
      mesh: new Float32Array(tris.flat(2)),
      at: [0, 0, 0],
      faces: [{ kind: "plane", first: 0, count: 2, reversed: false, normal: up, area: 1, meets: [] }],
      file: new Float32Array(tris.flat(2)),
      regions: [{ id: 1, layer: 1, outer: square(0, 0, 20, 10), holes: [], feature: { model: 1, key: "o", kind: "outline", floor: 0, areas: [left, right] } }],
      thickness: 12,
    };
    const table = faceTable(pick);
    expect([aimAt(table, 0), aimAt(table, 1)]).toEqual([{ target: { shape: 1, key: "area@left" } }, { target: { shape: 1, key: "area@right" } }]);
    expect(aimAt(table, 2)).toBeNull();
  });
});

describe("a wall over a fillet at a floor's edge", () => {
  it("is of the level it stands on, through the faces it meets", () => {
    // A floor at 6 out to x = 20, a fillet up to 8 by x = 22, then a wall to 10; and the level above from x = 20.
    const low: FlatArea = { key: "area@low", outer: square(0, 0, 20, 10), floor: 6 };
    const high: FlatArea = { key: "area@high", outer: square(20, 0, 40, 10), floor: 10 };
    const made = [
      { out: [0, 0, 1] as P3, tris: flat(0, 0, 20, 10, 6, [0, 0, 1]), normal: [0, 0, 1] as P3, meets: [1] },
      { out: [-1, 0, 1] as P3, tris: quad([20, 0, 6], [22, 0, 8], [22, 10, 8], [20, 10, 6], [-1, 0, 1]), normal: [-Math.SQRT1_2, 0, Math.SQRT1_2] as P3, meets: [0, 2] },
      { out: [-1, 0, 0] as P3, tris: quad([22, 0, 8], [22, 0, 10], [22, 10, 10], [22, 10, 8], [-1, 0, 0]), normal: [-1, 0, 0] as P3, meets: [1, 3] },
      { out: [0, 0, 1] as P3, tris: flat(22, 0, 40, 10, 10, [0, 0, 1]), normal: [0, 0, 1] as P3, meets: [2] },
    ];
    const numbers = made.flatMap((face) => face.tris.flat(2));
    const faces: PartFace[] = made.map((face, k) => ({ kind: "plane", first: k * 2, count: 2, reversed: false, normal: face.normal, area: 1, meets: face.meets }));
    const pick: PartPick = {
      mesh: new Float32Array(numbers),
      at: [0, 0, 0],
      faces,
      file: new Float32Array(numbers),
      regions: [{ id: 1, layer: 1, outer: square(0, 0, 40, 10), holes: [], feature: { model: 1, key: "o", kind: "outline", floor: 0, areas: [low, high] } }],
      thickness: 12,
    };
    const table = faceTable(pick);
    expect([0, 2, 4, 6].map((i) => aimAt(table, i))).toEqual([
      { target: { shape: 1, key: "area@low" } },
      { target: { shape: 1, key: "area@low" } },
      { target: { shape: 1, key: "area@low" } },
      { target: { shape: 1, key: "area@high" } },
    ]);
    // Without the faces, the wall is on no level: its foot is on none.
    expect(aimAt(faceTable({ ...pick, faces: undefined, file: undefined }), 4)).toEqual({ reason: REASONS.wall });
  });
});

describe("the triangles of a target", () => {
  it("are those of every face picked as it: a level's floor and the wall at its foot", () => {
    const { pick, names } = placed();
    const lit = trianglesOf(faceTable(pick), { shape: 1, key: "area@low" });
    expect([...new Set(lit.map((i) => names[i]))].sort()).toEqual(["low", "step"]);
    expect(lit).toHaveLength(names.filter((n) => n === "low" || n === "step").length);
  });
});

describe("the faces a part's mesh has", () => {
  const part = { triangles: new Float32Array(9 * 10), starts: [0, 4], faces: [{ first: 0, count: 4 }, { first: 4, count: 2 }, { first: 6, count: 4 }] as PartFace[] };

  it("are counted from the first triangle of the body placed, the mesh being of its triangles alone, in their order", () => {
    const one = facesOfMesh(part, 1);
    expect(one.faces!.map((f) => [f.first, f.count])).toEqual([
      [0, 2],
      [2, 4],
    ]);
    expect(one.file.length).toBe(6 * 9);
    expect(facesOfMesh(part, undefined).faces).toHaveLength(3);
    expect(facesOfMesh({ ...part, faces: undefined }, 0).faces).toBeUndefined();
  });

  it("tell the face of a triangle the pointer hits by its place among their runs", () => {
    expect([0, 3, 4, 5, 6, 9, 10, -1].map((i) => faceAt(part.faces!, i))).toEqual([0, 0, 1, 1, 2, 2, -1, -1]);
  });
});

describe("what is said and done of a face", () => {
  const { pick } = placed();
  const level: Aim = { target: { shape: 1, key: "area@low" } };

  it("names a level, a shape, the part whole, or says why not", () => {
    expect(aimWords(level, pick.regions, "block.step", 12, false)).toBe("Level 6 mm down, of shape 1 on block.step");
    expect(aimWords({ target: { shape: 2 } }, pick.regions, "block.step", 12, true)).toBe("Shape 2, on block.step, Ø 6, floor 10 mm deep, selected");
    expect(aimWords({ target: { shape: 1 } }, pick.regions, "block.step", 12, false)).toBe("The whole part: Shape 1, on block.step, outline, through");
    expect(aimWords({ reason: REASONS.unreachable }, pick.regions, "block.step", 12, false)).toBe("The tool cannot reach this face from above.");
  });

  it("offers a level only where levels are picked, and the part whole otherwise", () => {
    expect(offered(level, true)).toBe(level);
    expect(offered(level, false)).toEqual({ target: { shape: 1 } });
  });

  it("is shown picked: a level by itself or with its part whole, the part whole by its outline, another shape", () => {
    expect(targetPicked({ shape: 1, key: "area@low" }, { ids: [1], levels: {} }, 1)).toBe(true);
    expect(targetPicked({ shape: 1, key: "area@low" }, { ids: [1], levels: { "1": ["area@high"] } }, 1)).toBe(false);
    expect(targetPicked({ shape: 1 }, { ids: [1], levels: { "1": ["area@high"] } }, 1)).toBe(false);
    expect(targetPicked({ shape: 1 }, { ids: [1], levels: {} }, 1)).toBe(true);
    expect(targetPicked({ shape: 2 }, { ids: [2], levels: {} }, 1)).toBe(true);
  });

  it("on a click: a level as in the drawing, a shape's click that Shift only puts in and Ctrl only takes out, nothing clears", () => {
    const click = (more: Partial<Parameters<typeof faceAction>[0]>) => faceAction({ aim: level, onPart: true, add: false, take: false, picked: false, stepOpen: false, ...more });
    expect(click({})).toEqual({ type: "clickLevel", shape: 1, key: "area@low" });
    expect(click({ add: true })).toEqual({ type: "clickLevel", shape: 1, key: "area@low", add: true });
    expect(click({ take: true })).toEqual({ type: "clickLevel", shape: 1, key: "area@low", take: true });
    const hole: Aim = { target: { shape: 2 } };
    expect(click({ aim: hole })).toEqual({ type: "clickRegion", id: 2 });
    expect(click({ aim: hole, add: true })).toEqual({ type: "clickRegion", id: 2, add: true });
    expect(click({ aim: hole, add: true, picked: true })).toBeNull();
    expect(click({ aim: hole, take: true })).toBeNull();
    expect(click({ aim: hole, take: true, picked: true })).toEqual({ type: "clickRegion", id: 2 });
    expect(click({ aim: { reason: REASONS.underside } })).toBeNull();
    expect(click({ onPart: false, aim: null })).toEqual({ type: "setSelection", ids: [] });
    expect(click({ onPart: false, aim: null, add: true })).toBeNull();
    expect(click({ onPart: false, aim: null, stepOpen: true })).toBeNull();
  });

  it("on a click on the part's outer wall: the part whole, as its outline's line in the drawing, with Shift and Ctrl", () => {
    const wall = (more: Partial<Parameters<typeof faceAction>[0]>) =>
      faceAction({ aim: { target: { shape: 1 } }, onPart: true, add: false, take: false, picked: false, stepOpen: false, outline: 1, ...more });
    expect(wall({})).toEqual({ type: "clickWholePart", shape: 1 });
    expect(wall({ add: true })).toEqual({ type: "clickWholePart", shape: 1, add: true });
    expect(wall({ take: true })).toEqual({ type: "clickWholePart", shape: 1, take: true });
    expect(wall({ picked: true, stepOpen: true })).toEqual({ type: "clickWholePart", shape: 1 });
    // Another shape of the part is clicked as a shape.
    expect(wall({ aim: { target: { shape: 2 } } })).toEqual({ type: "clickRegion", id: 2 });
  });

  it("on a click on nothing, the same in the drawing as in the 3D view: it clears, but not with a key held or a step open", () => {
    expect(nothingClicked({ add: false, take: false, stepOpen: false })).toEqual({ type: "setSelection", ids: [] });
    expect(nothingClicked({ add: true, take: false, stepOpen: false })).toBeNull();
    expect(nothingClicked({ add: false, take: true, stepOpen: false })).toBeNull();
    expect(nothingClicked({ add: false, take: false, stepOpen: true })).toBeNull();
  });
});

describe("the table of a part's faces kept between moves of the pointer", () => {
  it("is made once, and again only when the drawing's shapes, the file, its body, the stock or the mesh are others", () => {
    let made = 0;
    const keep = tableCache(() => {
      made++;
      return { regions: [], outline: undefined, table: { of: new Uint32Array(), aims: [] } };
    });
    const source = { all: [] as DesignRegion[], file: {}, body: undefined, thickness: 10, mesh: new Float32Array(9) };
    const first = keep(1, source);
    for (let i = 0; i < 50; i++) expect(keep(1, { ...source })).toBe(first);
    expect(made).toBe(1);
    keep(1, { ...source, all: [] });
    keep(1, { ...source, all: [], file: {} });
    keep(1, { ...source, all: [], file: {}, body: 1 });
    expect(made).toBe(4);
    keep(2, source);
    expect(made).toBe(5);
    // A part not in the view keeps nothing.
    const none = tableCache(() => undefined);
    expect(none(1, source)).toBeUndefined();
  });
});

describe("whether a part's faces are of the triangles shown", () => {
  it("is so only for the faces at hand of the very triangles: not before they come, nor for another body's", () => {
    const part = { triangles: new Float32Array(27), starts: [0, 1], faces: [] };
    expect(facesFit(undefined, new Float32Array(27))).toBe(false);
    expect(facesFit(facesOfMesh(part, undefined), new Float32Array(27))).toBe(true);
    expect(facesFit(facesOfMesh(part, 1), new Float32Array(27))).toBe(false);
    expect(facesFit(facesOfMesh(part, 1), new Float32Array(18))).toBe(true);
  });

  it("is so for a part the reader gave no faces, which is picked by its triangles", () => {
    expect(facesFit(facesOfMesh({ triangles: new Float32Array(9) }, undefined), new Float32Array(9))).toBe(true);
  });
});

describe("a click in the view of the parts while shapes are picked", () => {
  const level: Aim = { target: { shape: 1, key: "area@low" } };
  const face = { aim: level, picked: false, stepOpen: false };
  const click = (more: Partial<Parameters<typeof pickAction>[0]>) => pickAction({ moved: false, hit: 1, add: false, editing: false, pickable: () => true, face, ...more });

  it("goes through the click of the Edit view: a drag of the view does nothing, nor a part that cannot be picked", () => {
    expect(click({})).toEqual({ type: "clickLevel", shape: 1, key: "area@low" });
    expect(click({ take: true })).toEqual({ type: "clickLevel", shape: 1, key: "area@low", take: true });
    expect(click({ moved: true })).toBeNull();
    expect(click({ pickable: () => false })).toBeNull();
    expect(click({ hit: null, face: { aim: null, picked: false, stepOpen: false } })).toEqual({ type: "setSelection", ids: [] });
    // In Edit a part is selected, as ever, and Ctrl adds or takes it as Shift does.
    expect(click({ editing: true, take: true })).toEqual({ type: "clickPart", id: 1, add: true });
  });

  it("twice takes the part whole by its outline; a part without one, nothing", () => {
    const { pick } = placed();
    expect(wholeAction(pick.regions)).toEqual({ type: "clickWholePart", shape: 1, sure: true });
    expect(wholeAction(pick.regions.filter((r) => r.id !== 1))).toBeNull();
  });
});

describe("whether the drawing is looked at in 3D", () => {
  it("while shapes are picked: when it has a part, unless the drawing was chosen", () => {
    const now = { arranging: false, hasModels: true, choice: {} };
    expect(solidShown(now)).toBe(true);
    expect(solidShown({ ...now, hasModels: false })).toBe(false);
    expect(solidShown({ ...now, choice: { pick: false } })).toBe(false);
  });

  it("while the drawing is edited: the same, by a choice of its own", () => {
    const now = { arranging: true, hasModels: true, choice: { pick: false } };
    expect(solidShown(now)).toBe(true);
    expect(solidShown({ ...now, hasModels: false })).toBe(false);
    expect(solidShown({ ...now, choice: { edit: false } })).toBe(false);
  });
});

describe("a flat face with holes, in thin fan triangles", () => {
  const up: P3 = [0, 0, 1];
  const [cx, cy, r] = [50, 30, 19];
  /** The mesh's hole is coarse, an octagon; the drawing's ring for it is fine, so that the chords of the one lie in the other's hole. */
  const octagon: P3[] = Array.from({ length: 8 }, (_, k) => [cx + r * Math.cos((k * Math.PI) / 4), cy + r * Math.sin((k * Math.PI) / 4), 6]);
  const fine: Ring = Array.from({ length: 64 }, (_, k) => [cx + r * Math.cos((k * Math.PI) / 32), cy + r * Math.sin((k * Math.PI) / 32)]);
  function plate(): { pick: PartPick; count: number } {
    const tris: P3[][] = [];
    for (let k = 0; k < 8; k++) {
      const [a, b] = [octagon[k], octagon[(k + 1) % 8]];
      const mid = [(a[0] + b[0]) / 2 - cx, (a[1] + b[1]) / 2 - cy];
      const len = Math.hypot(mid[0], mid[1]);
      // A thin triangle on the chord, its tip 3 mm out; and a long one out to the plate's edge.
      tris.push(tri(a, b, [cx + mid[0] + (mid[0] / len) * 3, cy + mid[1] + (mid[1] / len) * 3, 6], up));
      const out: P3 = [Math.min(100, Math.max(0, cx + (mid[0] / len) * 80)), Math.min(60, Math.max(0, cy + (mid[1] / len) * 80)), 6];
      tris.push(tri(a, b, out, up));
    }
    const mesh = new Float32Array(tris.flat(2));
    const outline: DesignRegion = { id: 1, layer: 1, outer: square(0, 0, 100, 60), holes: [], feature: { model: 1, key: "o", kind: "outline", floor: 0, areas: [{ key: "area@top", outer: square(0, 0, 100, 60), holes: [fine], floor: 6 }] } };
    return { pick: { mesh, at: [0, 0, 0], faces: [{ kind: "plane", first: 0, count: tris.length, reversed: false, normal: up, area: 1, meets: [] }], file: mesh, regions: [outline], thickness: 12 }, count: tris.length };
  }

  it("is one target over all its triangles, the thin ones along a hole's edge as the big ones", () => {
    const { pick, count } = plate();
    const table = faceTable(pick);
    const aims = Array.from({ length: count }, (_, i) => aimAt(table, i));
    for (const aim of aims) expect(aim).toEqual({ target: { shape: 1 } });
  });

  it("keeps two apart pieces of one flat face on their own levels", () => {
    const { pick, count } = plate();
    // A piece that touches no other, on the far side of the plate and inside no area but a second one.
    const far: P3[][] = [tri([200, 0, 6], [210, 0, 6], [200, 10, 6], up)];
    const mesh = new Float32Array([...pick.mesh, ...far.flat(2)]);
    const outline = pick.regions[0];
    const second: FlatArea = { key: "area@second", outer: square(195, 0, 215, 15), floor: 6 };
    const regions = [{ ...outline, feature: { ...outline.feature!, areas: [...outline.feature!.areas!, second] } }];
    const table = faceTable({ ...pick, mesh, file: mesh, faces: [{ kind: "plane", first: 0, count: count + 1, reversed: false, normal: up, area: 1, meets: [] }], regions });
    expect(aimAt(table, 0)).toEqual({ target: { shape: 1, key: "area@top" } });
    expect(aimAt(table, count)).toEqual({ target: { shape: 1, key: "area@second" } });
  });
});

describe("a flat face over two adjacent levels at the same height", () => {
  it("is each level where its triangles lie, in one piece as it is", () => {
    const up: P3 = [0, 0, 1];
    const tris = flat(0, 0, 40, 10, 6, up);
    const mesh = new Float32Array(tris.flat(2));
    // Two triangles whose centroids lie in the left level, then in the right one: the rectangle cut along its diagonal and its middle.
    const left: FlatArea = { key: "area@left", outer: square(0, 0, 20, 10), floor: 6 };
    const right: FlatArea = { key: "area@right", outer: square(20, 0, 40, 10), floor: 6 };
    const split = [tri([0, 0, 6], [20, 0, 6], [20, 10, 6], up), tri([0, 0, 6], [20, 10, 6], [0, 10, 6], up), tri([20, 0, 6], [40, 0, 6], [40, 10, 6], up), tri([20, 0, 6], [40, 10, 6], [20, 10, 6], up)];
    const all = new Float32Array(split.flat(2));
    expect(mesh.length).toBeGreaterThan(0);
    const pick: PartPick = {
      mesh: all,
      at: [0, 0, 0],
      faces: [{ kind: "plane", first: 0, count: 4, reversed: false, normal: up, area: 1, meets: [] }],
      file: all,
      regions: [{ id: 1, layer: 1, outer: square(0, 0, 40, 10), holes: [], feature: { model: 1, key: "o", kind: "outline", floor: 0, areas: [left, right] } }],
      thickness: 12,
    };
    const table = faceTable(pick);
    expect([0, 1, 2, 3].map((i) => aimAt(table, i))).toEqual([{ target: { shape: 1, key: "area@left" } }, { target: { shape: 1, key: "area@left" } }, { target: { shape: 1, key: "area@right" } }, { target: { shape: 1, key: "area@right" } }]);
  });
});

/**
 * A plate like the owner's: 60 by 40, 6 high, a bevel 1 mm wide round its top outer edge (shape 0, whose shape is the whole plate,
 * as the core gives an outside edge), and four countersunk holes Ø3.4, each countersink 1.5 mm wide an edge of its own (7, 9, 11,
 * 12, inside, whose shapes are the holes' circles); the holes themselves 6, 8, 10 and 13. `more`: faces and shapes beside them.
 */
function countersunk(more: { faces?: Made[]; regions?: DesignRegion[] } = {}): { pick: PartPick; names: string[] } {
  const up: P3 = [0, 0, 1];
  const [W, H, T, B] = [60, 40, 6, 1];
  const N = 24;
  const circle = (cx: number, cy: number, r: number, z: number): P3[] => Array.from({ length: N }, (_, k) => [cx + r * Math.cos((2 * Math.PI * k) / N), cy + r * Math.sin((2 * Math.PI * k) / N), z]);
  const holes: [number, number, number, number][] = [
    [10, 10, 6, 7],
    [50, 10, 8, 9],
    [10, 30, 10, 11],
    [50, 30, 13, 12],
  ];
  const faces: Made[] = [
    { name: "top", kind: "plane", out: up, normal: up, tris: flat(B, B, W - B, H - B, T, up) },
    { name: "bevel front", kind: "plane", out: [0, -1, 1], normal: [0, -Math.SQRT1_2, Math.SQRT1_2], tris: quad([0, 0, T - B], [W, 0, T - B], [W - B, B, T], [B, B, T], [0, -1, 1]) },
    { name: "bevel right", kind: "plane", out: [1, 0, 1], normal: [Math.SQRT1_2, 0, Math.SQRT1_2], tris: quad([W, 0, T - B], [W, H, T - B], [W - B, H - B, T], [W - B, B, T], [1, 0, 1]) },
    { name: "bevel back", kind: "plane", out: [0, 1, 1], normal: [0, Math.SQRT1_2, Math.SQRT1_2], tris: quad([W, H, T - B], [0, H, T - B], [B, H - B, T], [W - B, H - B, T], [0, 1, 1]) },
    { name: "bevel left", kind: "plane", out: [-1, 0, 1], normal: [-Math.SQRT1_2, 0, Math.SQRT1_2], tris: quad([0, H, T - B], [0, 0, T - B], [B, B, T], [B, H - B, T], [-1, 0, 1]) },
    { name: "outer front", kind: "plane", out: [0, -1, 0], normal: [0, -1, 0], tris: quad([0, 0, 0], [W, 0, 0], [W, 0, T - B], [0, 0, T - B], [0, -1, 0]) },
    { name: "underside", kind: "plane", out: [0, 0, -1], normal: [0, 0, -1], tris: flat(0, 0, W, H, 0, [0, 0, -1]) },
  ];
  for (const [cx, cy, hole, sink] of holes) {
    const [foot, lip, low] = [circle(cx, cy, 1.7, 4.5), circle(cx, cy, 3.2, T), circle(cx, cy, 1.7, 0)];
    const inward = (a: P3, b: P3): P3 => [cx - (a[0] + b[0]) / 2, cy - (a[1] + b[1]) / 2, 0];
    faces.push({
      name: `wall ${hole}`,
      kind: "cylinder",
      out: (p) => [cx - p[0], cy - p[1], 0],
      axis: up,
      at: [cx, cy, 0],
      reversed: true,
      tris: foot.flatMap((a, k) => quad(a, foot[(k + 1) % N], low[(k + 1) % N], low[k], inward(a, foot[(k + 1) % N]))),
    });
    faces.push({
      name: `countersink ${sink}`,
      kind: "cone",
      out: (p) => [cx - p[0], cy - p[1], 1],
      axis: up,
      at: [cx, cy, 0],
      reversed: true,
      tris: lip.flatMap((a, k) => quad(a, lip[(k + 1) % N], foot[(k + 1) % N], foot[k], [...inward(a, lip[(k + 1) % N]).slice(0, 2), 1] as P3)),
    });
  }
  faces.push(...(more.faces ?? []));
  const ring = (cx: number, cy: number, r: number): Ring => circle(cx, cy, r, 0).map(([x, y]) => [x, y]);
  const regions: DesignRegion[] = [
    { id: 0, layer: 1, outer: square(0, 0, W, H), holes: [], feature: { model: 1, key: "edge@top", kind: "edge", floor: T - B, top: T, edge: { side: "outside", width: B, angle: 45 } } },
    { id: 1, layer: 1, outer: square(0, 0, W, H), holes: holes.map(([cx, cy]) => ring(cx, cy, 1.7)), feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: [{ key: "area@top", outer: square(0, 0, W, H), holes: holes.map(([cx, cy]) => ring(cx, cy, 3.2)), floor: T }] } },
  ];
  for (const [cx, cy, hole, sink] of holes) {
    regions.push({ id: hole, layer: 1, outer: ring(cx, cy, 1.7), holes: [], feature: { model: 1, key: `way@${hole}`, kind: "area", floor: 0, top: 4.5, hole: { diameter: 3.4, end: "through" } } });
    regions.push({ id: sink, layer: 1, outer: ring(cx, cy, 1.7), holes: [], feature: { model: 1, key: `edge@${sink}`, kind: "edge", floor: 4.5, top: T, edge: { side: "inside", width: 1.5, angle: 45 } } });
  }
  regions.push(...(more.regions ?? []));
  const mesh: number[] = [];
  const list: PartFace[] = [];
  const names: string[] = [];
  for (const face of faces) {
    const first = mesh.length / 9;
    for (const t of face.tris) {
      for (const p of t) mesh.push(...p);
      names.push(face.name);
    }
    list.push({ kind: face.kind, first, count: face.tris.length, reversed: face.reversed ?? false, area: 1, meets: [], ...(face.normal ? { normal: face.normal } : {}), ...(face.axis ? { axis: face.axis } : {}), ...(face.at ? { at: face.at } : {}) });
  }
  const numbers = new Float32Array(mesh);
  return { pick: { mesh: numbers, at: [0, 0, 0], faces: list, file: numbers, regions, thickness: 8 }, names };
}

describe("a bevelled face of a part with edges inside edges", () => {
  it("is the edge whose own band it lies on: the bevel round the top is shape 0, each countersink its own edge", () => {
    const { pick, names } = countersunk();
    const aims = byFace(faceTable(pick), names);
    for (const side of ["front", "right", "back", "left"]) expect(aims[`bevel ${side}`], side).toEqual({ target: { shape: 0 } });
    for (const sink of [7, 9, 11, 12]) expect(aims[`countersink ${sink}`], `countersink ${sink}`).toEqual({ target: { shape: sink } });
    for (const hole of [6, 8, 10, 13]) expect(aims[`wall ${hole}`], `wall ${hole}`).toEqual({ target: { shape: hole } });
  });

  it("lights only its own faces: shape 0 picked is the bevel round the top, not the countersinks", () => {
    const { pick, names } = countersunk();
    const table = faceTable(pick);
    expect([...new Set(trianglesOf(table, { shape: 0 }).map((i) => names[i]))].sort()).toEqual(["bevel back", "bevel front", "bevel left", "bevel right"]);
    for (const sink of [7, 9, 11, 12]) expect([...new Set(trianglesOf(table, { shape: sink }).map((i) => names[i]))]).toEqual([`countersink ${sink}`]);
  });

  it("is so with the countersinks listed before the bevel round the top, and without the part's faces", () => {
    const { pick, names } = countersunk();
    const turned = { ...pick, regions: [...pick.regions].reverse() };
    for (const one of [turned, { ...pick, faces: undefined, file: undefined }]) {
      const aims = byFace(faceTable(one), names);
      expect(aims["bevel front"]).toEqual({ target: { shape: 0 } });
      for (const sink of [7, 9, 11, 12]) expect(aims[`countersink ${sink}`], `countersink ${sink}`).toEqual({ target: { shape: sink } });
    }
  });

  it("of a pocket's bevelled rim within the bevelled plate is the rim's edge, and the plate's bevel stays the plate's", () => {
    // A pocket 20 to 40 by 15 to 25, 2 deep, its rim bevelled 1 mm inside: the band runs 1 mm out of the pocket, from 5 to 6.
    const rim: Made[] = [
      { name: "rim front", kind: "plane", out: [0, 1, 1], normal: [0, Math.SQRT1_2, Math.SQRT1_2], tris: quad([19, 14, 6], [41, 14, 6], [40, 15, 5], [20, 15, 5], [0, 1, 1]) },
      { name: "rim left", kind: "plane", out: [1, 0, 1], normal: [Math.SQRT1_2, 0, Math.SQRT1_2], tris: quad([19, 26, 6], [19, 14, 6], [20, 15, 5], [20, 25, 5], [1, 0, 1]) },
    ];
    const pocket: DesignRegion = { id: 20, layer: 1, outer: square(20, 15, 40, 25), holes: [], feature: { model: 1, key: "area@pocket", kind: "area", floor: 4, top: 6 } };
    const edge: DesignRegion = { id: 21, layer: 1, outer: square(20, 15, 40, 25), holes: [], feature: { model: 1, key: "edge@rim", kind: "edge", floor: 5, top: 6, edge: { side: "inside", width: 1, angle: 45 } } };
    const { pick, names } = countersunk({ faces: rim, regions: [pocket, edge] });
    const aims = byFace(faceTable(pick), names);
    expect(aims["rim front"]).toEqual({ target: { shape: 21 } });
    expect(aims["rim left"]).toEqual({ target: { shape: 21 } });
    expect(aims["bevel front"]).toEqual({ target: { shape: 0 } });
  });
});

describe("the edge a point on a bevel is of", () => {
  // A plate's top edge bevelled 2 mm outside, from 4 up to 6, and a hole 3 mm from its front edge bevelled 2 mm inside: their
  // bands meet in a ridge, 1.5 mm from either line at 5.5 mm up. Each could hold a point near the ridge in plan.
  const plate: DesignRegion = { id: 1, layer: 1, outer: square(0, 0, 60, 40), holes: [], feature: { model: 1, key: "e1", kind: "edge", floor: 4, top: 6, edge: { side: "outside", width: 2, angle: 45 } } };
  const hole: DesignRegion = { id: 2, layer: 1, outer: square(10, 3, 20, 13), holes: [], feature: { model: 1, key: "e2", kind: "edge", floor: 4, top: 6, edge: { side: "inside", width: 2, angle: 45 } } };

  it("is the one whose bevel it lies on, by how far the bevel is from each line at its height", () => {
    // On the plate's bevel: 1.2 from its line, 1.2 up from its foot; 1.8 from the hole's line.
    expect(edgeAt([hole, plate], 15, 1.2, 5.2, 8)?.id).toBe(1);
    // On the hole's: the other way round.
    expect(edgeAt([plate, hole], 15, 1.8, 5.2, 8)?.id).toBe(2);
  });

  it("is none on the other side of an edge's line, past its width, or off its heights", () => {
    // Outside the plate; inside the hole's square (where the hole is); 2.5 mm in from the plate's edge, away from the hole; too low.
    expect(edgeAt([plate], 30, -0.5, 5, 8)).toBeUndefined();
    expect(edgeAt([hole], 15, 8, 5, 8)).toBeUndefined();
    expect(edgeAt([plate], 30, 20, 5.9, 8)).toBeUndefined();
    expect(edgeAt([plate], 30, 0.5, 3, 8)).toBeUndefined();
  });

  it("of a bevel along part of its rim is only near that stretch, not near the rest of the ring", () => {
    // The plate's front edge and the lower half of its right edge (points 0 to 1.5 of its ring).
    const part: DesignRegion = { ...plate, feature: { ...plate.feature!, edge: { side: "outside", width: 2, angle: 45, along: { from: 0, to: 1.5 } } } };
    expect(edgeAt([part], 30, 1.2, 5.2, 8)?.id).toBe(1);
    expect(edgeAt([part], 58.8, 10, 5.2, 8)?.id).toBe(1);
    // Beside the back edge, the left edge and the upper half of the right edge: the same distance from the ring's line, not on the stretch.
    expect(edgeAt([part], 30, 38.8, 5.2, 8)).toBeUndefined();
    expect(edgeAt([part], 1.2, 20, 5.2, 8)).toBeUndefined();
    expect(edgeAt([part], 58.8, 30, 5.2, 8)).toBeUndefined();
    // And the whole-ring bevel has them all.
    expect(edgeAt([plate], 30, 38.8, 5.2, 8)?.id).toBe(1);
  });

  it("exactly at a stretch's end is on it, and a hair past the end round the corner is not", () => {
    const part: DesignRegion = { ...plate, feature: { ...plate.feature!, edge: { side: "outside", width: 2, angle: 45, along: { from: 0, to: 1 } } } };
    // The front edge's end is the plate's corner (60, 0): the foot of the bevel there is on the line.
    expect(edgeAt([part], 60, 0, 4, 8)?.id).toBe(1);
    expect(edgeAt([part], 59, 0, 4.5, 8)?.id).toBe(1);
    // Up the right edge, which is not of the stretch: the same distance from the ring, on the rest of it.
    expect(edgeAt([part], 59, 5, 4.5, 8)).toBeUndefined();
  });

  it("of two bevels on one rim is the one whose stretch it lies on", () => {
    const first: DesignRegion = { ...plate, id: 3, feature: { ...plate.feature!, edge: { side: "outside", width: 2, angle: 45, along: { from: 0, to: 1 } } } };
    const second: DesignRegion = { ...plate, id: 4, feature: { ...plate.feature!, edge: { side: "outside", width: 2, angle: 45, along: { from: 2, to: 3 } } } };
    expect(edgeAt([first, second], 30, 1.2, 5.2, 8)?.id).toBe(3);
    expect(edgeAt([first, second], 30, 38.8, 5.2, 8)?.id).toBe(4);
    expect(edgeAt([first, second], 1.2, 20, 5.2, 8)).toBeUndefined();
  });

  it("of a rounding is told along its quarter round", () => {
    expect(bandAt({ floor: 4, top: 6, width: 2, rounding: false }, 5)).toBeCloseTo(1);
    expect(bandAt({ floor: 4, top: 6, width: 2, rounding: true }, 5)).toBeCloseTo(2 - Math.sqrt(3));
    expect(bandAt({ floor: 4, top: 6, width: 2, rounding: true }, 6)).toBeCloseTo(2);
    expect(bandAt({ floor: 4, top: 6, width: 2, rounding: true }, 4)).toBeCloseTo(0);
  });
});

describe("the shapes pointed at together, as at the button that adds the shapes alike", () => {
  const alike = { shape: 7, also: [9, 11] };

  it("light every face of each, and of none other", () => {
    const { pick, names } = countersunk();
    const table = faceTable(pick);
    const lit = (n: number) => table.aims[n];
    const pointed = table.aims.map((aim, n) => ("target" in lit(n) && aimPointed((aim as { target: { shape: number } }).target, alike) ? n : -1)).filter((n) => n >= 0);
    expect(pointed.map((n) => (table.aims[n] as { target: { shape: number } }).target.shape).sort((a, b) => a - b)).toEqual([7, 9, 11]);
    expect([...new Set(trianglesOf(table, alike).map((i) => names[i]))].sort()).toEqual(["countersink 11", "countersink 7", "countersink 9"]);
  });

  it("are another target than the first shape alone, and the same with the same shapes beside it", () => {
    expect(sameTarget(alike, { shape: 7 })).toBe(false);
    expect(sameTarget(alike, { shape: 7, also: [9, 11] })).toBe(true);
    expect(sameTarget(null, undefined)).toBe(true);
    // A level of a shape pointed at whole is lit; a level pointed at lights only itself.
    expect(aimPointed({ shape: 9, key: "a" }, alike)).toBe(true);
    expect(aimPointed({ shape: 1, key: "a" }, { shape: 1, key: "a" })).toBe(true);
    expect(aimPointed({ shape: 1, key: "b" }, { shape: 1, key: "a" })).toBe(false);
    expect(aimPointed({ shape: 1 }, { shape: 1, key: "a" })).toBe(false);
    expect(aimPointed({ shape: 1 }, null)).toBe(false);
  });
});

describe("a face of a shape the open step cannot cut, in 3D", () => {
  // The drawing's rule, by the open step: `givingWay`, which asks `givesWay`.
  const yieldsTo = (pick: PartPick, type: string, regionIds: number[] = []) => givingWay(pick.regions, { type, regionIds }, false);
  /** What each face is picked as, by its name, with the step open: as it is offered and passed over. */
  const passed = (pick: PartPick, names: string[], levels: boolean, yields: (shape: number) => boolean) => {
    const table = faceTable(pick);
    const out: Record<string, Aim | null> = {};
    names.forEach((name, i) => (out[name] ??= aimOffered(table, i, levels, yields)));
    return out;
  };
  const none: Aim = { reason: REASONS.notCut };

  it("with a chamfer open, is passed over: the part whole, by its top or its outer wall, and a hole are nothing; its edges are its own", () => {
    const { pick, names } = countersunk();
    const aims = passed(pick, names, false, yieldsTo(pick, "chamfer"));
    expect(aims.top).toEqual(none);
    expect(aims["outer front"]).toEqual(none);
    expect(aims["wall 6"]).toEqual(none);
    expect(aims["bevel front"]).toEqual({ target: { shape: 0 } });
    expect(aims["countersink 7"]).toEqual({ target: { shape: 7 } });
    // The underside is no target either way, and says its own reason.
    expect(aims.underside).toEqual({ reason: REASONS.underside });
  });

  it("with a drilling open, an edge is passed over and the hole is its own; with a pocket, a level is its own as before", () => {
    const { pick, names } = countersunk();
    const drilling = passed(pick, names, false, yieldsTo(pick, "drill"));
    expect(drilling["wall 6"]).toEqual({ target: { shape: 6 } });
    expect(drilling["bevel front"]).toEqual(none);
    expect(drilling["countersink 7"]).not.toEqual({ target: { shape: 7 } });
    expect(drilling.top).toEqual(none);
    const pocket = passed(pick, names, true, yieldsTo(pick, "pocket"));
    // The plate is of one level: its top is the part whole.
    expect(pocket.top).toEqual({ target: { shape: 1 } });
    expect(pocket["outer front"]).toEqual({ target: { shape: 1 } });
    expect(pocket["wall 6"]).toEqual({ target: { shape: 6 } });
    expect(pocket["bevel front"]).toEqual(none);
    // With nothing open, nothing is passed over.
    expect(passed(pick, names, true, () => false)["bevel front"]).toEqual({ target: { shape: 0 } });
  });

  it("with a pocket open, leaves its levels and shapes as they were: only an edge is passed over", () => {
    const { pick } = placed();
    const table = faceTable(pick);
    const yields = givingWay(pick.regions, { type: "pocket", regionIds: [] }, false);
    let levels = 0;
    for (let i = 0; i < table.of.length; i++) {
      const was = offered(aimAt(table, i)!, true);
      const edge = "target" in was && pick.regions.find((r) => r.id === was.target.shape)?.feature?.kind === "edge";
      if ("target" in was && was.target.key !== undefined) levels++;
      expect(aimOffered(table, i, true, yields), `triangle ${i}`).toEqual(edge ? expect.anything() : was);
    }
    expect(levels).toBeGreaterThan(0);
  });

  it("is not passed over where the step holds the shape, so that a click takes it out", () => {
    const { pick, names } = countersunk();
    const aims = passed(pick, names, false, yieldsTo(pick, "chamfer", [1, 6]));
    expect(aims.top).toEqual({ target: { shape: 1 } });
    expect(aims["wall 6"]).toEqual({ target: { shape: 6 } });
  });

  it("is what lies under the edge where the step can cut that, and nothing where it cannot", () => {
    // A face picked as edge 5, with hole 6 under it; another with the reason it is no target under it.
    const table: FaceTable = { of: new Uint32Array([0, 0, 1]), aims: [{ target: { shape: 5 } }, { target: { shape: 6 } }, { reason: REASONS.slope }], under: new Int32Array([1, 2, -1]) };
    const yields = (shape: number) => shape === 5;
    expect(aimOffered(table, 0, false, yields)).toEqual({ target: { shape: 6 } });
    expect(aimOffered(table, 1, false, yields)).toEqual(none);
    expect(aimOffered(table, 2, false, yields)).toEqual({ target: { shape: 6 } });
    expect(aimOffered(table, 0, false, () => false)).toEqual({ target: { shape: 5 } });
    expect(aimOffered(table, 3, false, yields)).toBeNull();
    // What lies under is passed over too where the step cannot cut it.
    expect(aimOffered(table, 0, false, () => true)).toEqual(none);
    expect(aimPassed(table, 0, 1, false, yields)).toEqual({ target: { shape: 6 } });
  });

  it("is told what lies under an edge only for a face picked as an edge", () => {
    const { pick, names } = countersunk();
    const table = faceTable(pick);
    names.forEach((name, i) => {
      const edgeFace = name.startsWith("bevel") || name.startsWith("countersink");
      expect(table.under![i] >= 0, name).toBe(edgeFace);
    });
  });

  it("twice: the part whole only where the open step can cut its outline, or holds it", () => {
    const { pick } = countersunk();
    expect(wholeAction(pick.regions, yieldsTo(pick, "chamfer"))).toBeNull();
    expect(wholeAction(pick.regions, yieldsTo(pick, "drill"))).toBeNull();
    expect(wholeAction(pick.regions, yieldsTo(pick, "chamfer", [1]))).toEqual({ type: "clickWholePart", shape: 1, sure: true });
    expect(wholeAction(pick.regions, yieldsTo(pick, "pocket"))).toEqual({ type: "clickWholePart", shape: 1, sure: true });
    expect(wholeAction(pick.regions, yieldsTo(pick, "contour"))).toEqual({ type: "clickWholePart", shape: 1, sure: true });
  });
});

describe("a part's plain edge in 3D", () => {
  // A plate 20 by 20 and 10 high, its top at the stock's, a hole 6 wide right through at (10, 10): its top a ring round the hole, in
  // triangles from the hole's eight corners to the plate's four. Its plain edges: the hole's rim (3) and the plate's top edge (4).
  const C = 10;
  const corners: [number, number][] = [[0, 0], [20, 0], [20, 20], [0, 20]];
  const octagon = (z: number): P3[] => Array.from({ length: 8 }, (_, k) => [C + 3 * Math.cos((k * Math.PI) / 4), C + 3 * Math.sin((k * Math.PI) / 4), z]);
  const nearest = (x: number, y: number) => corners.reduce((best, c, j) => (Math.hypot(c[0] - x, c[1] - y) < Math.hypot(corners[best][0] - x, corners[best][1] - y) ? j : best), 0);

  function plate(regions?: (all: DesignRegion[]) => DesignRegion[]): { pick: PartPick; names: string[] } {
    const up: P3 = [0, 0, 1];
    const top = octagon(10);
    const low = octagon(0);
    // The ring round the hole: each side of the octagon to the plate's corner nearest it, and a triangle of two corners where that changes.
    const ring: P3[][] = [];
    const across: P3[][] = [];
    for (let k = 0; k < 8; k++) {
      const [a, b] = [top[k], top[(k + 1) % 8]];
      const j = nearest((a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
      ring.push(tri(a, b, [...corners[j], 10] as P3, up));
      const next = nearest((b[0] + top[(k + 2) % 8][0]) / 2, (b[1] + top[(k + 2) % 8][1]) / 2);
      if (next !== j) across.push(tri(b, [...corners[j], 10] as P3, [...corners[next], 10] as P3, up));
    }
    const made: Made[] = [
      { name: "ring", kind: "plane", out: up, normal: up, tris: ring },
      { name: "across", kind: "plane", out: up, normal: up, tris: across },
      { name: "front", kind: "plane", out: [0, -1, 0], normal: [0, -1, 0], tris: quad([0, 0, 0], [20, 0, 0], [20, 0, 10], [0, 0, 10], [0, -1, 0]) },
      { name: "right", kind: "plane", out: [1, 0, 0], normal: [1, 0, 0], tris: quad([20, 0, 0], [20, 20, 0], [20, 20, 10], [20, 0, 10], [1, 0, 0]) },
      { name: "back", kind: "plane", out: [0, 1, 0], normal: [0, 1, 0], tris: quad([0, 20, 0], [20, 20, 0], [20, 20, 10], [0, 20, 10], [0, 1, 0]) },
      { name: "left", kind: "plane", out: [-1, 0, 0], normal: [-1, 0, 0], tris: quad([0, 0, 0], [0, 20, 0], [0, 20, 10], [0, 0, 10], [-1, 0, 0]) },
      {
        name: "wall",
        kind: "cylinder",
        out: (p) => [C - p[0], C - p[1], 0],
        axis: up,
        at: [C, C, 0],
        reversed: true,
        tris: top.flatMap((a, k) => quad(a, top[(k + 1) % 8], low[(k + 1) % 8], low[k], [C - (a[0] + top[(k + 1) % 8][0]) / 2, C - (a[1] + top[(k + 1) % 8][1]) / 2, 0])),
      },
    ];
    const mesh: number[] = [];
    const faces: PartFace[] = [];
    const names: string[] = [];
    for (const face of made) {
      const first = mesh.length / 9;
      for (const t of face.tris) {
        for (const p of t) mesh.push(...p);
        names.push(face.name);
      }
      faces.push({ kind: face.kind, first, count: face.tris.length, reversed: face.reversed ?? false, area: 1, meets: [], ...(face.normal ? { normal: face.normal } : {}), ...(face.axis ? { axis: face.axis } : {}), ...(face.at ? { at: face.at } : {}) });
    }
    const hole: Ring = octagon(0).map(([x, y]) => [x, y]);
    const all: DesignRegion[] = [
      { id: 1, layer: 1, outer: square(0, 0, 20, 20), holes: [hole], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: [{ key: "area@top", outer: square(0, 0, 20, 20), holes: [hole], floor: 10 } as FlatArea] } },
      { id: 2, layer: 1, outer: hole, holes: [], feature: { model: 1, key: "hole@0", kind: "hole", floor: 0, top: 10, hole: { diameter: 6, end: "through" } } },
      { id: 3, layer: 1, outer: hole, holes: [], feature: { model: 1, key: "plain@hole", kind: "edge", floor: 10, top: 10, edge: { side: "inside", width: 0 } } },
      { id: 4, layer: 1, outer: square(0, 0, 20, 20), holes: [], feature: { model: 1, key: "plain@top", kind: "edge", floor: 10, top: 10, edge: { side: "outside", width: 0 } } },
    ];
    return { pick: { mesh: new Float32Array(mesh), at: [0, 0, 0], faces, file: new Float32Array(mesh), regions: regions ? regions(all) : all, thickness: 10 }, names };
  }
  const yieldsTo = (pick: PartPick, type?: string, regionIds: number[] = []) => givingWay(pick.regions, type ? { type, regionIds } : undefined, false);
  const aims = (pick: PartPick, names: string[], yields: (shape: number) => boolean) => {
    const table = faceTable(pick);
    return names.map((name, i) => [name, aimOffered(table, i, false, yields)] as const);
  };

  it("with a chamfer open, is what a click on the wall under it takes, wherever on the wall", () => {
    const { pick, names } = plate();
    const said = aims(pick, names, yieldsTo(pick, "chamfer"));
    for (const [name, aim] of said) {
      if (name === "wall") expect(aim, name).toEqual({ target: { shape: 3 } });
      if (["front", "right", "back", "left"].includes(name)) expect(aim, name).toEqual({ target: { shape: 4 } });
    }
  });

  it("with a chamfer open, is what a click on the level face near its ring takes, and a click farther off is what the face is without it", () => {
    const { pick, names } = plate();
    const { pick: bare } = plate((all) => all.filter((r) => r.id !== 3 && r.id !== 4));
    const [table, without] = [faceTable(pick), faceTable(bare)];
    const [yields, yieldsBare] = [yieldsTo(pick, "chamfer"), yieldsTo(bare, "chamfer")];
    const onHole = (p: P3) => Math.abs(Math.hypot(p[0] - C, p[1] - C) - 3) < 1e-3;
    const onSide = (p: P3, q: P3) => [0, 1].some((a) => [0, 20].some((v) => Math.abs(p[a] - v) < 1e-6 && Math.abs(q[a] - v) < 1e-6));
    let [near, far] = [0, 0];
    names.forEach((name, i) => {
      if (name !== "ring" && name !== "across") return;
      const c = [0, 1, 2].map((k) => Array.from(pick.mesh.slice(i * 9 + k * 3, i * 9 + k * 3 + 3)) as P3);
      for (let k = 0; k < 3; k++) {
        const [p, q, r] = [c[k], c[(k + 1) % 3], c[(k + 2) % 3]];
        // Just in from the middle of a side on a ring: within reach of that ring, and no other.
        const at: P3 = [0, 1, 2].map((a) => 0.97 * ((p[a] + q[a]) / 2) + 0.03 * r[a]) as P3;
        const shape = onHole(p) && onHole(q) ? 3 : onSide(p, q) ? 4 : null;
        if (shape === null) continue;
        expect(aimOffered(table, i, false, yields, at), `${name} ${i} near`).toEqual({ target: { shape } });
        near++;
      }
      // Its middle lies farther than the reach from both rings: as without them, the plate's top, at the stock's surface.
      const middle: P3 = [0, 1, 2].map((a) => (c[0][a] + c[1][a] + c[2][a]) / 3) as P3;
      expect(Math.min(Math.abs(Math.hypot(middle[0] - C, middle[1] - C) - 3), middle[0], middle[1], 20 - middle[0], 20 - middle[1])).toBeGreaterThan(RIM_CLICK);
      expect(aimOffered(table, i, false, yields, middle), `${name} ${i} far`).toEqual(aimOffered(without, i, false, yieldsBare, middle));
      expect(aimOffered(table, i, false, yields, middle)).toEqual({ reason: REASONS.nothingAbove });
      // Without where the pointer is, a level face is not taken as a rim.
      expect(aimOffered(table, i, false, yields)).toEqual(aimOffered(without, i, false, yieldsBare));
      far++;
    });
    expect([near > 8, far > 8]).toEqual([true, true]);
  });

  it("with a drilling, a pocket, a contour or no step open, is passed over: every face is as it is without plain edges", () => {
    const { pick, names } = plate();
    const { pick: bare } = plate((all) => all.filter((r) => r.id !== 3 && r.id !== 4));
    expect(faceTable(bare).rim).toBeUndefined();
    for (const type of ["drill", "pocket", "contour", undefined]) {
      expect(aims(pick, names, yieldsTo(pick, type)), String(type)).toEqual(aims(bare, names, yieldsTo(bare, type)));
    }
    // A drilling takes the hole by its wall, as without them.
    expect(aims(pick, names, yieldsTo(pick, "drill")).find(([name]) => name === "wall")![1]).toEqual({ target: { shape: 2 } });
  });

  it("is never what a face is lit as: the table's own aims are as without plain edges", () => {
    const { pick } = plate();
    const { pick: bare } = plate((all) => all.filter((r) => r.id !== 3 && r.id !== 4));
    const [table, without] = [faceTable(pick), faceTable(bare)];
    for (let i = 0; i < table.of.length; i++) expect(aimAt(table, i), `triangle ${i}`).toEqual(aimAt(without, i));
  });

  it("lost, is not there to be picked", () => {
    const { pick, names } = plate((all) => all.map((r) => (r.id === 3 ? { ...r, feature: { ...r.feature!, lost: true } } : r)));
    const said = aims(pick, names, yieldsTo(pick, "chamfer"));
    expect(said.find(([name]) => name === "wall")![1]).not.toEqual({ target: { shape: 3 } });
  });

  it("beside a bevel, leaves the bevel's face its edge's", () => {
    const { pick, names } = placed();
    const regions = [...pick.regions, { id: 9, layer: 1, outer: ring8(0).map(([x, y]) => [x, y] as [number, number]), holes: [], feature: { model: 1, key: "plain@low", kind: "edge" as const, floor: 6, top: 6, edge: { side: "inside" as const, width: 0 } } }];
    const withPlain = { ...pick, regions };
    const table = faceTable(withPlain);
    const yields = givingWay(regions, { type: "chamfer", regionIds: [] }, false);
    names.forEach((name, i) => {
      if (name === "bevel") expect(aimOffered(table, i, false, yields)).toEqual({ target: { shape: 3 } });
      if (name === "wall") expect(aimOffered(table, i, false, yields)).toEqual({ target: { shape: 9 } });
    });
  });
});

describe("a part with many plain edges", () => {
  // 400 holes' rims, 48 sides each, on a top of 40 000 triangles at their height: measuring every corner against every ring, as at
  // first, is two thousand million segments.
  const rims: DesignRegion[] = Array.from({ length: 400 }, (_, n) => {
    const [cx, cy] = [5 + 10 * (n % 20), 5 + 10 * Math.floor(n / 20)];
    const ring: Ring = Array.from({ length: 48 }, (_, k) => [cx + 3 * Math.cos((k * Math.PI) / 24), cy + 3 * Math.sin((k * Math.PI) / 24)]);
    return { id: 10 + n, layer: 1, outer: ring, holes: [], feature: { model: 1, key: `plain@${n}`, kind: "edge", floor: 10, top: 10, edge: { side: "inside", width: 0 } } };
  });

  it("finds the rim near a point by measuring only the segments near it", () => {
    const grid = rimGrid(rims, 1.5);
    let found = 0;
    for (let x = 0.25; x < 200; x += 0.5)
      for (let y = 0.25; y < 200; y += 2.5) {
        const region = grid.near(x, y, 10, 1.5);
        if (region) {
          found++;
          const n = region.id - 10;
          const [cx, cy] = [5 + 10 * (n % 20), 5 + 10 * Math.floor(n / 20)];
          expect(Math.abs(Math.hypot(x - cx, y - cy) - 3)).toBeLessThanOrEqual(1.5 + 0.01);
        }
      }
    const asked = 400 * 80;
    expect(found).toBeGreaterThan(0);
    // Every ring at that height has 400 × 48 segments: a point is measured against a few dozen at most.
    expect(grid.measured / asked).toBeLessThan(40);
    // At another height, none is measured.
    const before = grid.measured;
    expect(grid.near(5, 2, 4, 1.5)).toBeUndefined();
    expect(grid.measured).toBe(before);
  });

  it("makes the table without measuring every triangle against every ring", () => {
    const up: P3 = [0, 0, 1];
    const mesh: number[] = [];
    for (let x = 0; x < 200; x++) for (let y = 0; y < 100; y++) for (const t of flat(x, 2 * y, x + 1, 2 * y + 2, 10, up)) for (const p of t) mesh.push(...p);
    const count = mesh.length / 9;
    const outline: DesignRegion = { id: 1, layer: 1, outer: square(0, 0, 200, 200), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: [{ key: "area@top", outer: square(0, 0, 200, 200), floor: 10 }] } };
    const rings = { reads: 0, most: 5 * 400 * 48 };
    // The part's own triangles: gone through a few times each, not once for each other.
    const corners = { reads: 0, most: 20 * 40000 * 9 };
    const watched = rims.map((rim) => ({ ...rim, outer: counted(rim.outer, rings) }));
    const table = faceTable({ mesh: counted(new Float32Array(mesh), corners), at: [0, 0, 0], faces: [{ kind: "plane", first: 0, count, reversed: false, area: 1, meets: [], normal: up }], file: new Float32Array(mesh), regions: [outline, ...watched], thickness: 12 });
    expect(count).toBe(40000);
    expect(table.rimFlat?.some((v) => v === 1)).toBe(true);
    // A ring's points are read a few times each to file its segments; the first way read every ring for every corner.
    expect(rings.reads).toBeGreaterThan(0);
    expect(rings.reads).toBeLessThanOrEqual(rings.most);
    expect(corners.reads).toBeGreaterThan(0);
    expect(corners.reads).toBeLessThanOrEqual(corners.most);
  });
});

describe("the reach of a click beside a plain edge's rim", () => {
  const up: P3 = [0, 0, 1];
  const plain = (id: number, ring: Ring, floor: number): DesignRegion => ({ id, layer: 1, outer: ring, holes: [], feature: { model: 1, key: `plain@${id}`, kind: "edge", floor, top: floor, edge: { side: "outside", width: 0 } } });
  // One level face 100 mm across at 10, two triangles whose corners are all far from every ring.
  const table = (rings: DesignRegion[]) => {
    const mesh = new Float32Array(flat(0, 0, 100, 100, 10, up).flat().flat());
    const outline: DesignRegion = { id: 1, layer: 1, outer: square(0, 0, 100, 100), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: [{ key: "area@top", outer: square(0, 0, 100, 100), floor: 10 }] } };
    const t = faceTable({ mesh, at: [0, 0, 0], faces: [{ kind: "plane", first: 0, count: 2, reversed: false, area: 1, meets: [], normal: up }], file: mesh, regions: [outline, ...rings], thickness: 12 });
    return t;
  };
  const ring = plain(5, square(40, 40, 60, 60), 10);
  const pick = (t: FaceTable, at: P3, reach?: number) => {
    const found = [0, 1].map((i) => aimOffered(t, i, false, () => false, at, reach));
    return found;
  };

  it("takes a click 3 mm from the ring only with a reach of 3 or more, whichever triangle it lands in", () => {
    const t = table([ring]);
    const at: P3 = [43, 50, 10];
    const edge = { target: { shape: 5 } };
    expect(t.rimFlat?.every((v) => v === 1)).toBe(true);
    for (const aim of pick(t, at)) expect(aim).not.toEqual(edge);
    for (const aim of pick(t, at, 4)) expect(aim).toEqual(edge);
    // Short of the ring by a tenth: the face as it is without the edge, the same as with no reach given.
    expect(pick(t, at, 2.9)).toEqual(pick(t, at));
  });

  it("gives way with any other step open, whatever the reach: the face is picked as it was", () => {
    const t = table([ring]);
    const yields = (shape: number) => shape === 5;
    for (const i of [0, 1]) {
      const without = aimOffered(t, i, true, yields);
      expect(without).toEqual({ target: { shape: 1 } });
      expect(aimOffered(t, i, true, yields, [41, 50, 10], 6)).toEqual(without);
    }
  });

  it("holds a reach to RIM_MOST, and to RIM_CLICK at the least", () => {
    const t = table([ring]);
    const edge = { target: { shape: 5 } };
    for (const aim of pick(t, [40 - RIM_MOST - 0.5, 50, 10], 100)) expect(aim).not.toEqual(edge);
    for (const aim of pick(t, [40 - RIM_MOST + 0.1, 50, 10], 100)) expect(aim).toEqual(edge);
    for (const aim of pick(t, [43, 50, 10], 0.1)) expect(aim).not.toEqual(edge);
    for (const aim of pick(t, [40 - RIM_CLICK + 0.1, 50, 10], 0)) expect(aim).toEqual(edge);
    for (const aim of pick(t, [43, 50, 10], NaN)) expect(aim).not.toEqual(edge);
  });

  it("takes of two rings in reach the nearer", () => {
    const t = table([ring, plain(6, square(30, 40, 38, 60), 10)]);
    expect(pick(t, [38.5, 50, 10], 5)).toEqual([{ target: { shape: 6 } }, { target: { shape: 6 } }]);
    expect(pick(t, [39.5, 50, 10], 5)).toEqual([{ target: { shape: 5 } }, { target: { shape: 5 } }]);
  });

  it("is of the click's height: a ring at another height is not picked", () => {
    const t = table([plain(5, square(40, 40, 60, 60), 5)]);
    expect(t.rimFlat?.some((v) => v === 1)).toBe(false);
    for (const aim of pick(t, [41, 50, 10], 6)) expect(aim).not.toEqual({ target: { shape: 5 } });
    const both = table([plain(5, square(40, 40, 60, 60), 5), plain(6, square(30, 30, 70, 70), 10)]);
    for (const aim of pick(both, [41, 50, 10], 6)) expect(aim).not.toEqual({ target: { shape: 5 } });
  });

  it("is a reach of 8 pixels, wider at a slant, never under 1.5 mm or over 6", () => {
    expect(RIM_PIXELS).toBe(8);
    expect(rimReach(0.5, 1)).toBeCloseTo(4);
    expect(rimReach(0.5, 0.5)).toBeCloseTo(6);
    expect(rimReach(0.4, 0.8)).toBeCloseTo(4);
    expect(rimReach(0.4, 0.5)).toBeGreaterThan(rimReach(0.4, 1));
    expect(rimReach(0.01, 1)).toBe(RIM_CLICK);
    expect(rimReach(100, 1)).toBe(RIM_MOST);
    expect(rimReach(0.5, -0.5)).toBeCloseTo(6);
    expect(rimReach(0.1, 0)).toBeCloseTo(3.2);
    for (const bad of [0, -1, NaN, Infinity]) expect(rimReach(bad, 1)).toBe(RIM_CLICK);
    expect(rimReach(1, NaN)).toBe(RIM_CLICK);
  });

  it("is worked out from the view: depth, field of view, height in pixels, the ray's slant", () => {
    // 90 degrees over 400 px at 200 mm: 1 mm a pixel, 8 mm, held to 6; at 100 mm 0.5 mm a pixel, 4 mm.
    expect(rimReachAt(100, 90, 400, -1)).toBeCloseTo(2 * 100 / 400 * 8);
    expect(rimReachAt(200, 90, 400, -1)).toBe(RIM_MOST);
    expect(rimReachAt(100, 90, 400, -0.5)).toBeCloseTo(6);
    expect(rimReachAt(100, 90, 0, -1)).toBe(RIM_CLICK);
  });
});
