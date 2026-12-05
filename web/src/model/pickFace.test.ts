// What each face of a part is picked as in the 3D view, on a made-up stepped block: a high level and a low one with a wall between,
// a round hole in the low one, a bevel along one top edge, an overhang and the underside. Made in the part's own frame as it
// stands, its file being that frame stood back, and placed as the core places a part: moved, lifted, turned about Z.

import { describe, expect, it } from "vitest";
import type { DesignRegion, FlatArea, PlacedModel, Ring } from "../core/types";
import { aimAt, aimWords, faceAction, faceAt, nothingClicked, tableCache, faceTable, facesOfMesh, offered, REASONS, targetPicked, trianglesOf, wholeAction, type Aim, type FaceTable, type PartPick } from "./pickFace";
import { pickAction } from "./turnRings";
import { keptPickView, pickIn3d, solidShown } from "../state/solidView";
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
  it("while shapes are picked: when it has a part, unless the drawing was chosen in this browser", () => {
    expect(pickIn3d(null)).toBe(true);
    expect(pickIn3d(keptPickView(false))).toBe(false);
    expect(pickIn3d(keptPickView(true))).toBe(true);
    const now = { arranging: false, hasModels: true, editSolid: false, pickSolid: pickIn3d(null) };
    expect(solidShown(now)).toBe(true);
    expect(solidShown({ ...now, hasModels: false })).toBe(false);
    expect(solidShown({ ...now, pickSolid: false })).toBe(false);
  });

  it("while the drawing is edited: only when asked for there, as before", () => {
    const now = { arranging: true, hasModels: true, editSolid: false, pickSolid: true };
    expect(solidShown(now)).toBe(false);
    expect(solidShown({ ...now, editSolid: true })).toBe(true);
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
