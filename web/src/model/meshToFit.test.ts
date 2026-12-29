// A body with too many triangles is read coarser: with a reader that is made
// up, whose count goes by the angle, and with the real one on a filleted block,
// under a small most.

import { OcctKernel, type ShapeHandle } from "occt-wasm";
import { describe, expect, it } from "vitest";
import { COARSEST_ANGLE, MOST_TRIANGLES } from "./meshToFit";
import { isPart, usablePart } from "./parts";
import { ANGLE, DEFLECTION, type ReadPart } from "./reader";
import { readStep } from "./readStep";
import { scaledPart } from "./scaledPart";

type Files = { readFileSync(path: URL, encoding: "utf8"): string };
const { readFileSync }: Files = await import("node:" + "fs");

const h = (n: number) => n as ShapeHandle;

/**
 * A file of bodies 1, 2 and on, each of so many triangles at an angle, `counts`. As the real reader, a shape meshed once gives the
 * same mesh whatever it is asked for next, and a copy has none. `flat` of each mesh's triangles have no size, and the
 * others lie at `corners`, sloped to every axis.
 */
function reader(counts: ((angle: number) => number)[], flat = 0, corners = [0, 0, 0, 1, 0, 1, 0, 1, 1]) {
  const asked: [number, number, number][] = [];
  const released: number[] = [];
  const faced: number[] = [];
  const kept = new Map<number, number>();
  let copies = 0;
  const solids = counts.map((_, i) => h(i + 1));
  const bodyOf = (shape: number) => (shape >= 100 ? Math.floor(shape / 100) : shape);
  const k = {
    importStep: () => h(0),
    subShapeCount: () => counts.length,
    getSubShapes: (shape: number, kind: string) => {
      if (kind === "solid") return solids;
      if (shape === 0 && counts.length > 1) return [];
      faced.push(shape);
      return [h(shape * 1000)];
    },
    copy: (shape: number) => h((shape || 1) * 100 + ++copies),
    release: (shape: number) => released.push(shape),
    hashCode: () => 7,
    edgeToFaceMap: () => [],
    surfaceType: () => "other",
    shapeOrientation: () => "forward",
    getSurfaceArea: () => 1,
    meshShape: (shape: number, { linearDeflection, angularDeflection }: { linearDeflection: number; angularDeflection: number }) => {
      asked.push([shape, linearDeflection, angularDeflection]);
      if (!kept.has(shape)) kept.set(shape, angularDeflection);
      const n = counts[bodyOf(shape || 1) - 1](kept.get(shape)!);
      const indices = Uint32Array.from({ length: n * 3 }, (_, i) => (i < flat * 3 ? 0 : i % 3));
      return { positions: new Float32Array(corners), normals: new Float32Array(9), indices, faceGroups: new Int32Array([0, n * 3, 7]), faceCount: 1 };
    },
  } as unknown as OcctKernel;
  return { k, asked, released, faced };
}

const read = (k: OcctKernel, most: number, deflection = DEFLECTION) => readStep(k, new ArrayBuffer(0), { deflection, angle: ANGLE }, undefined, most);
/** Fewer triangles the further the surface may turn: `n` at 0.1, by the square. */
const bySquare = (n: number) => (angle: number) => Math.round(n * (ANGLE / angle) ** 2);

describe("a body with more triangles than may be kept", () => {
  it("is left as it was where it has not more: meshed once, at the angle asked for", () => {
    const { k, asked } = reader([() => 1000]);
    const part = read(k, 1000);
    expect(asked).toEqual([[0, DEFLECTION, ANGLE]]);
    expect(part.triangles).toHaveLength(9000);
    expect("coarser" in part).toBe(false);
  });

  it("is meshed again at the angle that aims at nine tenths of the most, of a copy, as far off the true surface as before", () => {
    const { k, asked, faced } = reader([bySquare(1100)]);
    const part = read(k, 1000, DEFLECTION / 4);
    const angle = ANGLE * Math.sqrt(1100 / 900);
    expect(asked).toEqual([
      [0, DEFLECTION / 4, ANGLE],
      [101, DEFLECTION / 4, angle],
    ]);
    expect(part.coarser).toEqual([{ body: 0, angle }]);
    expect(part.triangles).toHaveLength(900 * 9);
    // The faces are told from the shape that was meshed, and their runs are of the triangles kept.
    expect(faced).toContain(101);
    expect(part.faces!.map((face) => [face.first, face.count])).toEqual([[0, 900]]);
  });

  it("is meshed once more at 0.2 where that is not enough, and the first copy is let go of", () => {
    const { k, asked, released } = reader([(angle) => (angle >= 0.2 ? 800 : angle > ANGLE ? 1050 : 1100)]);
    const part = read(k, 1000);
    expect(asked.map((one) => one[2])).toEqual([ANGLE, ANGLE * Math.sqrt(1100 / 900), COARSEST_ANGLE]);
    expect(released).toEqual([101]);
    expect(part.coarser).toEqual([{ body: 0, angle: COARSEST_ANGLE }]);
  });

  it("is never meshed past 0.2", () => {
    const { k, asked } = reader([bySquare(3900)]);
    expect(read(k, 1000).coarser).toEqual([{ body: 0, angle: COARSEST_ANGLE }]);
    expect(asked.map((one) => one[2])).toEqual([ANGLE, COARSEST_ANGLE]);
  });

  it("is as it was first meshed where it does not fit at 0.2 either, and no coarser is said", () => {
    const { k, released } = reader([(angle) => (angle > ANGLE ? 1500 : 2000)]);
    const part = read(k, 1000);
    expect(part.triangles).toHaveLength(2000 * 9);
    expect("coarser" in part).toBe(false);
    expect(released).toEqual([101, 102]);
  });

  it("is as it was first meshed where the reader fails at the coarser angle", () => {
    const { k } = reader([bySquare(1100)]);
    k.copy = () => {
      throw new Error("out of memory");
    };
    const part = read(k, 1000);
    expect(part.triangles).toHaveLength(1100 * 9);
    expect("coarser" in part).toBe(false);
  });

  it("is counted without the triangles of no size, which the core leaves out", () => {
    const { k, asked } = reader([() => 1005], 5);
    expect(read(k, 1000).coarser).toBeUndefined();
    expect(asked).toHaveLength(1);
  });

  it("is left as it was where the core counts it within the most on one of its sides, its upright walls left out", () => {
    // They look across x: with x up they stand upright.
    const { k, asked } = reader([() => 1100], 0, [0, 0, 0, 1, 0, 0, 0, 1, 1]);
    expect(read(k, 1000).coarser).toBeUndefined();
    expect(asked).toHaveLength(1);
  });

  it("is the only one of several read again, and is named by its place among them, the bodies told one by one", () => {
    const { k, asked } = reader([() => 500, bySquare(1100), () => 300]);
    const told: number[] = [];
    const part = readStep(k, new ArrayBuffer(0), { deflection: DEFLECTION, angle: ANGLE }, (done) => told.push(done), 1000);
    expect(asked.map((one) => one[0])).toEqual([1, 2, 201, 3]);
    expect(told).toEqual([1, 2, 3]);
    expect(part.coarser).toEqual([{ body: 1, angle: ANGLE * Math.sqrt(1100 / 900) }]);
    expect(part.starts).toEqual([0, 500, 1400]);
    expect(part.faces!.map((face) => [face.first, face.count])).toEqual([
      [0, 500],
      [500, 900],
      [1400, 300],
    ]);
  });
});

describe("what a part says of its bodies read coarser", () => {
  const part = (coarser?: unknown) => ({ triangles: new Float32Array(9), size: [1, 1, 1], bodies: 1, kinds: {}, ...(coarser === undefined ? {} : { coarser }) }) as ReadPart;

  it("is part of it at another size, and where its faces are set aside", () => {
    const said = [{ body: 0, angle: 0.15 }];
    expect(scaledPart(part(said), 2).coarser).toEqual(said);
    expect(isPart(part(said))).toBe(true);
    expect(usablePart({ ...part(said), faces: "none" })?.coarser).toEqual(said);
  });

  it("makes no part of one where it is not bodies of the part with their angles", () => {
    for (const bad of ["all", [null], [{ body: 1, angle: 0.15 }], [{ body: -1, angle: 0.15 }], [{ body: 0.5, angle: 0.15 }], [{ body: 0 }], [{ body: 0, angle: NaN }]]) {
      expect(usablePart(part(bad)), JSON.stringify(bad)).toBeUndefined();
    }
  });
});

describe("the most triangles", () => {
  it("is the core's", () => {
    const core = readFileSync(new URL("../../../crates/inlay-wasm/src/lib.rs", import.meta.url), "utf8");
    const said = core.match(/const MOST_TRIANGLES: usize = ([\d_]+);/);
    expect(Number(said![1].replaceAll("_", ""))).toBe(MOST_TRIANGLES);
  });
});

describe("what the page calls upright", () => {
  it("is what the core calls so", () => {
    const [page, core] = ["./meshToFit.ts", "../../../crates/inlay-core/src/model.rs"].map((path) => readFileSync(new URL(path, import.meta.url), "utf8"));
    const said = Number(core.match(/^const UPRIGHT: f64 = ([\de.-]+);/m)![1]);
    expect(Number(page.match(/^const UPRIGHT = ([\de.-]+);/m)![1])).toBe(said);
  });
});

describe("the real reader on a filleted block", () => {
  /** The edges of a mesh that one triangle only has, corners at one point taken as one. */
  function open(triangles: Float32Array): number {
    const edges = new Map<string, number>();
    const at = (i: number) => `${triangles[i].toFixed(4)},${triangles[i + 1].toFixed(4)},${triangles[i + 2].toFixed(4)}`;
    for (let t = 0; t < triangles.length; t += 9) {
      const corners = [at(t), at(t + 3), at(t + 6)];
      for (let j = 0; j < 3; j++) {
        const [a, b] = [corners[j], corners[(j + 1) % 3]];
        if (a === b) continue;
        const edge = a < b ? `${a}|${b}` : `${b}|${a}`;
        edges.set(edge, (edges.get(edge) ?? 0) + 1);
      }
    }
    return [...edges.values()].filter((n) => n === 1).length;
  }

  it("has fewer triangles at the coarser angle, whole, its faces fitting them; and where none fits, those it had", async () => {
    const k = await OcctKernel.init();
    const box = k.makeBox(40, 30, 10);
    const block = k.getSubShapes(k.fillet(box, k.getSubShapes(box, "edge"), 3), "solid")[0];
    const file = new TextEncoder().encode(k.exportStep(block)).buffer as ArrayBuffer;
    k.releaseAll();
    const at = (most?: number) => {
      const part = readStep(k, file, { deflection: DEFLECTION, angle: ANGLE }, undefined, most);
      k.releaseAll();
      return part;
    };
    const fine = at();
    const count = fine.triangles.length / 9;
    expect("coarser" in fine).toBe(false);

    const coarse = at(Math.round(count * 0.8));
    const kept = coarse.triangles.length / 9;
    expect(kept).toBeLessThanOrEqual(count * 0.8);
    expect(coarse.coarser).toHaveLength(1);
    expect(coarse.coarser![0].angle).toBeGreaterThan(ANGLE);
    expect(coarse.coarser![0].angle).toBeLessThanOrEqual(COARSEST_ANGLE);
    expect(open(coarse.triangles)).toBe(0);
    expect(coarse.faces).toHaveLength(fine.faces!.length);
    expect(coarse.faces!.map((face) => face.kind).sort()).toEqual(fine.faces!.map((face) => face.kind).sort());
    let next = 0;
    for (const face of coarse.faces!) {
      expect(face.first).toBe(next);
      next += face.count;
    }
    expect(next).toBe(kept);
    expect(usablePart(coarse)).toBe(coarse);

    expect(at(100)).toEqual(fine);
  });
});
