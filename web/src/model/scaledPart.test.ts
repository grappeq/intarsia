// The one place a part is scaled: every field the reader gives, and that no name a part is kept under is that of another size.

import { describe, expect, it } from "vitest";
import type { PlacedModel } from "../core/types";
import { sameStanding } from "./features";
import { standingKey } from "./notes";
import { outlineKey } from "./outline";
import { createParts, MOST_SCALED, type PartCache } from "./parts";
import { DEFLECTION, type FaceKind, type PartFace, type ReadPart } from "./reader";
import { deflectionFor, fileOfName, partName, readScaled, scaledPart, withScale, type PartOf } from "./scaledPart";
import { shownKey, shownOf } from "./shown";
import { sameStance, stanceOf } from "./stance";

/** A face with every field a face may have, so that one added to `PartFace` is met here (`Required`) before it is forgotten. */
const face = (kind: FaceKind, first: number): Required<PartFace> => ({
  kind,
  first,
  count: 2,
  reversed: first % 4 === 0,
  normal: [0, 0.6, 0.8],
  axis: [0.6, 0, 0.8],
  at: [10, -20, 30],
  radius: 4,
  semiAngle: 0.5,
  minor: 1.5,
  sweep: 3.1,
  area: 50,
  meets: [0, 1],
});
const KINDS: FaceKind[] = ["plane", "cylinder", "cone", "torus", "sphere", "other"];
const whole: Required<ReadPart> = {
  triangles: Float32Array.from({ length: 9 * 12 }, (_, i) => i - 30),
  size: [80, 60, 12],
  bodies: 2,
  starts: [0, 4],
  coarser: [{ body: 1, angle: 0.15 }],
  kinds: { plane: 1, cylinder: 1 },
  faces: KINDS.map((kind, i) => face(kind, i * 2)),
  facesSetAside: true,
  made: { kind: "cuboid", width: 80, height: 60, tall: 12 },
};

describe("a part of another size", () => {
  it.each([0.5, 1.2, 3])("at %s has every length so many times as long, every area by the square, and all else as it was", (k) => {
    const got = scaledPart(whole, k);
    expect(Object.keys(got).sort()).toEqual(Object.keys(whole).sort());
    expect(got.triangles).toBeInstanceOf(Float32Array);
    got.triangles.forEach((v, i) => expect(v).toBeCloseTo(whole.triangles[i] * k, 4));
    expect(got.size).toEqual([80 * k, 60 * k, 12 * k]);
    const { triangles: _t, size: _s, faces, ...rest } = got;
    const { triangles: _wt, size: _ws, faces: _wf, ...was } = whole;
    expect(rest).toEqual(was);
    // A face field by field: one more field in a face must be given its place here.
    faces!.forEach((now, i) => {
      const { at, radius, minor, area, ...same } = now;
      const { at: _a, radius: _r, minor: _m, area: _ar, ...before } = whole.faces[i];
      expect(same).toEqual(before);
      expect({ at, radius, minor, area }).toEqual({ at: [10 * k, -20 * k, 30 * k], radius: 4 * k, minor: 1.5 * k, area: 50 * k * k });
    });
    // What the reader gave is left as it is, and at 1 is the part itself.
    expect(whole.size).toEqual([80, 60, 12]);
    expect(scaledPart(whole, 1)).toBe(whole);
  });

  it("says no field a face or a part has not", () => {
    const plain: ReadPart = { triangles: new Float32Array(9), size: [1, 1, 1], bodies: 1, kinds: {}, faces: [{ kind: "other", first: 0, count: 1, reversed: false, area: 2, meets: [] }] };
    const got = scaledPart(plain, 2);
    expect(Object.keys(got)).not.toContain("starts");
    expect(got.faces).toEqual([{ kind: "other", first: 0, count: 1, reversed: false, area: 8, meets: [] }]);
    const { faces: _f, ...none } = plain;
    expect("faces" in scaledPart(none, 2)).toBe(false);
  });

  it("is read as much finer as it is made larger, then scaled", async () => {
    const asked: number[] = [];
    const read = readScaled(async (_bytes, deflection) => (asked.push(deflection), whole));
    expect((await read(new Uint8Array(1), 4)).size).toEqual([320, 240, 48]);
    expect(await read(new Uint8Array(1), 1)).toBe(whole);
    expect(asked).toEqual([DEFLECTION / 4, DEFLECTION]);
    expect(deflectionFor(0.5)).toBe(DEFLECTION * 2);
  });
});

describe("what names a part says its size", () => {
  const fingerprint = "a".repeat(64);
  const placed = (scale?: number, extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint, name: "p", up: "+z", at: [0, 0], size: [1, 1, 1], ...(scale === undefined ? {} : { scale }), ...extra });
  const sizes = [undefined, 0.5, 1.2, 1.2000001, 3, 10].map((scale) => placed(scale));
  const apart = (names: string[]) => expect(new Set(names).size).toBe(names.length);

  it("in its name, which is the fingerprint alone at the file's size", () => {
    apart(sizes.map(partName));
    expect(partName(placed())).toBe(fingerprint);
    expect(partName(placed(1))).toBe(fingerprint);
    expect(sizes.map((one) => fileOfName(partName(one)))).toEqual(sizes.map(() => fingerprint));
  });

  it("in how it stands, tilted too, and in every key made of that", () => {
    const tilted = sizes.map((one) => ({ ...one, tilt: [30, 20] as [number, number] }));
    apart([...sizes, ...tilted].map(stanceOf));
    // As the core's `tilt::said` has it.
    expect([stanceOf(placed()), stanceOf(placed(1.2)), stanceOf(placed(1.2, { tilt: [30, 20] }))]).toEqual(["+z", "+z*1.2", "+z*1.2~30~20"]);
    apart(sizes.map(standingKey));
    apart(sizes.map(outlineKey));
    // The keys what is known of a model's file is forgotten by still begin with its fingerprint.
    for (const one of sizes) expect(standingKey(one).startsWith(`${fingerprint}|`)).toBe(true);
    expect(sameStance(placed(1.2), placed(3))).toBe(false);
    expect(sameStance(placed(), placed(1))).toBe(true);
    expect(sameStanding(placed(1.2), placed())).toBe(false);
  });

  it("in what 3D is drawn from", () => {
    const triangles = new Float32Array(9);
    apart(sizes.map((one) => shownKey(shownOf([one], () => ({ outlines: triangles })).parts)));
  });

  it("is left out for the file's size", () => {
    expect("scale" in withScale(placed(3), 1)).toBe(false);
    expect(withScale(placed(), 3).scale).toBe(3);
  });
});

describe("the parts of one file at several sizes", () => {
  const of = (scale?: number): PartOf => ({ fingerprint: "a".repeat(64), scale });
  const made = (scale: number): ReadPart => ({ triangles: new Float32Array(9), size: [scale, scale, scale], bodies: 1, kinds: {} });
  function world() {
    const reads: number[] = [];
    const kept = new Map<string, ReadPart>();
    const cache: PartCache = { get: async (one) => kept.get(partName(one)), put: async (one, part) => void kept.set(partName(one), part) };
    return { reads, kept, partOf: createParts(async (_bytes, scale) => (reads.push(scale), made(scale)), async () => new Uint8Array(1), cache) };
  }

  it("are each their own, read once, and never given for one another", async () => {
    const { partOf, reads, kept } = world();
    const all = await Promise.all([of(), of(1.2), of(3), of(1), of(1.2)].map((one) => partOf(one)));
    expect(all.map((part) => part.size[0])).toEqual([1, 1.2, 3, 1, 1.2]);
    expect(reads).toEqual([1, 1.2, 3]);
    expect([...kept.keys()]).toEqual([of(), of(1.2), of(3)].map(partName));
  });

  it("are let go of past a few, those of the file's own size never", async () => {
    const { partOf, reads, kept } = world();
    await partOf(of());
    const scales = Array.from({ length: MOST_SCALED + 2 }, (_, i) => 2 + i);
    for (const scale of scales) await partOf(of(scale));
    kept.clear();
    reads.length = 0;
    await partOf(of());
    await partOf(of(scales.at(-1)));
    expect(reads).toEqual([]);
    expect((await partOf(of(2))).size[0]).toBe(2);
    expect(reads).toEqual([2]);
  });
});
