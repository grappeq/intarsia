import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { roundPaint } from "../components/roundStock";
import { snapshotsOf, type TimelineSnapshots } from "./maps";
import { roundCellAt, roundMesh, roundOf, roundOfPreview, rowEnds, type RoundBar } from "./roundBar";

/** A bar of `radius(column, row)`, 1 mm columns from x 0. */
function bar(columns: number, rows: number, radius: (i: number, k: number) => number, against: number[] = []): RoundBar {
  const radii = new Float32Array(columns * rows);
  for (let k = 0; k < rows; k++) for (let i = 0; i < columns; i++) radii[k * columns + i] = radius(i, k);
  return { columns, rows, cell: 1, start: 0, reaches: 10, radii, against: Float32Array.from(against) };
}

const AXIS = { y: 20, z: -10 };
const grey = () => [0.5, 0.5, 0.5];

/** The triangles drawn, each as its three points `[x, from the axis y, from the axis z]`. */
function triangles(mesh: ReturnType<typeof roundMesh>): [number, number, number][][] {
  const at = (v: number): [number, number, number] => [mesh.positions[v * 3], mesh.positions[v * 3 + 1] - AXIS.y, mesh.positions[v * 3 + 2] - AXIS.z];
  return Array.from({ length: mesh.index.length / 3 }, (_, t) => [0, 1, 2].map((c) => at(mesh.index[t * 3 + c])));
}
const out = (p: readonly number[]) => Math.hypot(p[1], p[2]);
/** The triangles that stand across the bar at one x: faces. */
const faces = (mesh: ReturnType<typeof roundMesh>, x: number) => triangles(mesh).filter((t) => t.every((p) => p[0] === x));

describe("a cylinder", () => {
  const mesh = roundMesh(bar(4, 8, () => 5), AXIS, "", grey);

  it("is as far from the axis as its radius, along its own length", () => {
    const points = triangles(mesh).flat();
    for (const p of points) {
      expect(p[0]).toBeGreaterThanOrEqual(0);
      expect(p[0]).toBeLessThanOrEqual(4);
      if (out(p) > 1e-3) expect(out(p)).toBeCloseTo(5, 4);
    }
    expect(Math.max(...points.map((p) => p[0]))).toBe(4);
  });

  it("is closed at both ends, and has no face within", () => {
    expect(faces(mesh, 0)).toHaveLength(8);
    expect(faces(mesh, 4)).toHaveLength(8);
    for (const x of [1, 2, 3]) expect(faces(mesh, x)).toHaveLength(0);
    // Each edge of a closed surface is of two triangles: the points at one place are one.
    const edges = new Map<string, number>();
    for (const t of triangles(mesh)) {
      const names = t.map((p) => p.map((v) => v.toFixed(3)).join(","));
      if (new Set(names).size < 3) continue;
      for (let i = 0; i < 3; i++) {
        const edge = [names[i], names[(i + 1) % 3]].sort().join(" ");
        edges.set(edge, (edges.get(edge) ?? 0) + 1);
      }
    }
    expect([...edges.values()].every((n) => n === 2)).toBe(true);
  });
});

describe("the bar's own ends", () => {
  const xs = (mesh: ReturnType<typeof roundMesh>) => triangles(mesh).flat().map((p) => p[0]);
  // The positions are single floats.
  const near = (mesh: ReturnType<typeof roundMesh>, x: number) => faces(mesh, Math.fround(x));

  it("ends the mesh where the bar ends, and closes it there, where the last column reaches past", () => {
    const mesh = roundMesh(bar(5, 8, () => 5), AXIS, "", grey, [0, 4.25]);
    expect(Math.max(...xs(mesh))).toBe(4.25);
    expect(near(mesh, 4.25)).toHaveLength(8);
    expect(faces(mesh, 5)).toHaveLength(0);
  });

  it("draws nothing of a column that lies wholly past an end, and closes at the bar's own", () => {
    const mesh = roundMesh({ ...bar(6, 8, () => 5), start: -1.5 }, AXIS, "", grey, [0, 3.5]);
    expect([Math.min(...xs(mesh)), Math.max(...xs(mesh))]).toEqual([0, 3.5]);
    expect(near(mesh, 0)).toHaveLength(8);
    expect(near(mesh, 3.5)).toHaveLength(8);
    // Six columns from -1.5: the first is all before 0, the last from 3.5 on.
    expect(mesh.index.length / 3).toBe(4 * 8 * 2 + 16);
  });

  it("makes no sliver of a column the end meets", () => {
    const mesh = roundMesh({ ...bar(5, 8, () => 5), cell: 0.1 }, AXIS, "", grey, [0, 0.1 * 3]);
    expect(mesh.index.length / 3).toBe(3 * 8 * 2 + 16);
  });
});

describe("the way round", () => {
  // Out to 9 along row 0 only, to 7 along the row at 90.
  const one = bar(1, 4, (_, k) => [9, 7, 5, 5][k]);
  const furthest = (lie: string, r: number) => triangles(roundMesh(one, AXIS, lie, grey)).flat().find((p) => Math.abs(out(p) - r) < 1e-3)!;

  it("has row 0 up and the row at 90 at the back", () => {
    expect(furthest("", 9)[2]).toBeCloseTo(9, 4);
    expect(furthest("", 7)[1]).toBeCloseTo(7, 4);
  });

  it("lies at the angle of the step shown: turned 90, the back is up", () => {
    const at90 = "1,0,0,0,0,-1,0,1,0";
    expect(furthest(at90, 7)[2]).toBeCloseTo(7, 4);
    expect(furthest(at90, 9)[1]).toBeCloseTo(-9, 4);
  });

  it("finds the cell a point of the surface is on, turned or not", () => {
    const checked = { ...one, against: Float32Array.from([0.1, 0.2, 0.3, 0.4]) };
    expect(roundCellAt(checked, AXIS, "", { x: 0.5, y: AXIS.y + 7, z: AXIS.z })).toMatchObject({ column: 0, row: 1 });
    expect(roundCellAt(checked, AXIS, "1,0,0,0,0,-1,0,1,0", { x: 0.5, y: AXIS.y, z: AXIS.z + 7 })!.difference).toBeCloseTo(0.2);
    expect(roundCellAt(checked, AXIS, "", { x: 9, y: AXIS.y, z: AXIS.z + 9 })).toBeNull();
  });
});

describe("shoulders, slopes and gaps", () => {
  const ends = (radii: number[]) => {
    const [left, right] = [new Float32Array(radii.length), new Float32Array(radii.length)];
    rowEnds(bar(radii.length, 3, (i) => radii[i]), 0, left, right);
    return { left: [...left], right: [...right] };
  };

  it("keeps a shoulder a face, high or low", () => {
    expect(ends([6, 6, 4, 4])).toEqual({ left: [6, 6, 4, 4], right: [6, 6, 4, 4] });
    const low = ends([6, 6, 5.75, 5.75]);
    expect([low.right[1], low.left[2]]).toEqual([6, 5.75]);
    const mesh = roundMesh(bar(4, 8, (i) => (i < 2 ? 6 : 4)), AXIS, "", grey);
    const face = faces(mesh, 2).flat();
    expect(face.length).toBeGreaterThan(0);
    expect(new Set(face.map((p) => Math.round(out(p))))).toEqual(new Set([4, 6]));
  });

  it("draws a slope as one, with no faces on it", () => {
    const taper = bar(5, 8, (i) => 6 - i * 0.5);
    expect(ends([6, 5.5, 5, 4.5, 4]).right[1]).toBe(5.25);
    const mesh = roundMesh(taper, AXIS, "", grey);
    for (const x of [1, 2, 3, 4]) expect(faces(mesh, x)).toHaveLength(0);
  });

  it("leaves a gap where the radius is 0, closed on both sides, with nothing across it", () => {
    const mesh = roundMesh(bar(5, 8, (i) => (i === 2 ? 0 : 5)), AXIS, "", grey);
    for (const t of triangles(mesh)) {
      const xs = t.map((p) => p[0]);
      expect(Math.min(...xs) < 3 && Math.max(...xs) > 2 && Math.min(...xs) !== Math.max(...xs)).toBe(false);
    }
    expect(faces(mesh, 2).length).toBeGreaterThan(0);
    expect(faces(mesh, 3).length).toBeGreaterThan(0);
    expect(roundMesh(bar(3, 8, () => 0), AXIS, "", grey).index).toHaveLength(0);
  });
});

describe("the colours", () => {
  const linear = (hex: string) => {
    const c = new THREE.Color(hex);
    return [c.r, c.g, c.b];
  };

  it("gives NaN and no difference the material's own", () => {
    const paint = roundPaint("#c8a070", 0.05);
    expect(Array.from(paint(NaN))).toEqual(linear("#c8a070"));
    expect(Array.from(paint(0))).toEqual(linear("#c8a070"));
    expect(Array.from(paint(1))).not.toEqual(linear("#c8a070"));
    expect(Array.from(paint(1))).not.toEqual(Array.from(roundPaint("#c8a070", 0.05)(-1)));
  });

  it("colours nothing where the comparison is off", () => {
    expect(Array.from(roundPaint("#c8a070", null)(1))).toEqual(linear("#c8a070"));
  });

  it("gives each cell its own", () => {
    const mesh = roundMesh(bar(2, 4, () => 5, [1, NaN, 1, NaN, 1, NaN, 1, NaN]), AXIS, "", (d) => (Number.isNaN(d) ? [0, 0, 0] : [1, 0, 0]));
    for (let v = 0; v < 16; v++) expect(mesh.colors[v * 3]).toBe(mesh.positions[v * 3] < 1 || (mesh.positions[v * 3] === 1 && Math.floor(v / 4) === 1) ? 1 : 0);
  });
});

describe("what the core gives", () => {
  const given = bar(2, 4, () => 5);
  const calls = {
    roundGrid: (at: number) => Float64Array.from(at ? [2, 4, 1, 0, 10] : []),
    roundRadii: () => given.radii,
    roundAgainst: () => new Float32Array(0),
  };

  it("is nothing where the calls are missing or give no grid", () => {
    expect(roundOf({}, 1)).toEqual({});
    expect(roundOf(calls, 0)).toEqual({});
    expect(roundOf({ ...calls, roundRadii: () => new Float32Array(3) }, 1)).toEqual({});
  });

  it("goes with its point of the list", () => {
    const flat = () => new Float32Array(1);
    const timeline = { heights: flat, owners: () => new Uint8Array(1), unders: flat, floors: flat, ...calls } as TimelineSnapshots;
    const [fresh, after] = snapshotsOf(timeline, 1);
    expect(fresh.round).toBeUndefined();
    expect(after.round).toEqual(given);
  });
});

describe("a large grid", () => {
  it("is made of the 200,000 numbers the core gives at most", () => {
    const mesh = roundMesh(bar(500, 400, (i, k) => 5 + ((i + k) % 7) * 0.01), AXIS, "", grey);
    expect(mesh.positions.length / 3).toBe(2 * 200_000 + 2);
    expect(mesh.index.length % 3).toBe(0);
  });
});

describe("the round bar of a step's own preview", () => {
  const grid = new Float64Array([2, 4, 0.5, 1, 7]);
  const radii = new Float32Array([6, 6, 6, 6, 6, 6, 6, 6]);

  it("is made of the three getters, with the difference where a part is checked", () => {
    const against = new Float32Array(8).fill(0.2);
    expect(roundOfPreview({ roundGrid: grid, roundRadii: radii, roundAgainst: against }).round).toEqual({ columns: 2, rows: 4, cell: 0.5, start: 1, reaches: 7, radii, against });
    expect(roundOfPreview({ roundGrid: grid, roundRadii: radii }).round?.against).toHaveLength(0);
  });

  it("is none for a step on a flat stock, whose getters give nothing", () => {
    expect(roundOfPreview({ roundGrid: undefined, roundRadii: undefined, roundAgainst: undefined })).toEqual({});
  });
});
