// A part's faces as the reader gives them. The fixtures are faces as the
// reader read them from parts it made itself (occt-wasm 5.18.6): a plate with
// a hole ending in a 118 degree point, and a file of two bodies.

import { describe, expect, it, vi } from "vitest";
import type { PartFace } from "./reader";
import { areFaces, facesInRange, partInRange } from "./faces";
import { createParts, isPart, usablePart } from "./parts";
import point from "./fixtures/point-118.faces.json";
import two from "./fixtures/two-bodies-small.faces.json";

const pointFaces = point.faces as PartFace[];
const twoFaces = two.faces as PartFace[];
const copy = (faces: PartFace[]): PartFace[] => structuredClone(faces);

describe("a part's faces as the reader gives them", () => {
  it("are one face to every triangle, in order, with the hole's wall and its point told apart", () => {
    expect(areFaces(pointFaces, point.triangles)).toBe(true);
    const wall = pointFaces.find((face) => face.kind === "cylinder")!;
    const cone = pointFaces.find((face) => face.kind === "cone")!;
    // A hole's wall looks in, against its surface's normal, which looks out from the axis.
    expect(wall).toMatchObject({ reversed: true, radius: 2, axis: [0, 0, 1], at: [30, 20, 5] });
    expect(wall.sweep).toBeCloseTo(2 * Math.PI, 9);
    // A 118 degree point: the cone's side is 59 degrees off its axis.
    expect((cone.semiAngle! * 180) / Math.PI).toBeCloseTo(59, 9);
    expect(cone.reversed).toBe(true);
    // They meet each other, and each says so.
    expect(wall.meets).toContain(pointFaces.indexOf(cone));
    pointFaces.forEach((face, i) => face.meets.forEach((j) => expect(pointFaces[j].meets).toContain(i)));
  });

  it("are of two bodies body by body, a body beginning where a face does", () => {
    expect(areFaces(twoFaces, two.triangles, two.starts)).toBe(true);
    expect(areFaces(twoFaces, two.triangles, [0, two.starts[1] + 1])).toBe(false);
  });

  it("are refused when a run goes past the end, leaves a gap or overlaps, or a face meets one that is not there or itself", () => {
    const past = copy(pointFaces);
    past[past.length - 1].count += 1;
    expect(areFaces(past, point.triangles)).toBe(false);
    const gap = copy(pointFaces);
    gap[3].first += 1;
    expect(areFaces(gap, point.triangles)).toBe(false);
    const short = copy(pointFaces).slice(0, -1);
    expect(areFaces(short, point.triangles)).toBe(false);
    const away = copy(pointFaces);
    away[0].meets = [...away[0].meets, pointFaces.length];
    expect(areFaces(away, point.triangles)).toBe(false);
    const itself = copy(pointFaces);
    itself[2].meets = [2];
    expect(areFaces(itself, point.triangles)).toBe(false);
  });

  it("are refused as formats.md and the core refuse them: a face of no triangle, meets out of order, twice or one way only, bodies not one after the other", () => {
    const none = copy(pointFaces);
    none.splice(1, 0, { ...none[1], first: none[1].first, count: 0, meets: [] });
    for (let i = 2; i < none.length; i++) none[i].meets = none[i].meets.map((j) => (j >= 1 ? j + 1 : j));
    expect(areFaces(none, point.triangles)).toBe(false);
    const unsorted = copy(pointFaces);
    unsorted[2].meets = [...unsorted[2].meets].reverse();
    expect(areFaces(unsorted, point.triangles)).toBe(false);
    const twice = copy(pointFaces);
    twice[2].meets = [twice[2].meets[0], ...twice[2].meets];
    expect(areFaces(twice, point.triangles)).toBe(false);
    const oneWay = copy(pointFaces);
    oneWay[0].meets = oneWay[0].meets.filter((j) => j !== 1);
    expect(areFaces(oneWay, point.triangles)).toBe(false);
    expect(areFaces(twoFaces, two.triangles, [0, 0])).toBe(false);
    expect(areFaces(twoFaces, two.triangles, [two.starts[1]])).toBe(false);
  });

  it("are refused for a kind or a number that is not one", () => {
    const kind = copy(pointFaces);
    (kind[0] as { kind: string }).kind = "bspline";
    expect(areFaces(kind, point.triangles)).toBe(false);
    const radius = copy(pointFaces);
    radius.find((face) => face.kind === "cylinder")!.radius = NaN;
    expect(areFaces(radius, point.triangles)).toBe(false);
    const axis = copy(pointFaces);
    axis.find((face) => face.kind === "cylinder")!.axis = [0, 1] as unknown as [number, number, number];
    expect(areFaces(axis, point.triangles)).toBe(false);
    expect(areFaces({}, point.triangles)).toBe(false);
  });
});

describe("the faces of one body of a file with several", () => {
  it("are those of its triangles, counted from its first triangle, meeting only each other", () => {
    const second = facesInRange(twoFaces, [two.starts[1], two.triangles])!;
    const first = facesInRange(twoFaces, [0, two.starts[1]])!;
    expect(first.length + second.length).toBe(twoFaces.length);
    expect(second[0].first).toBe(0);
    expect(areFaces(second, two.triangles - two.starts[1])).toBe(true);
    expect(areFaces(first, two.starts[1])).toBe(true);
    // The blind hole's wall in the second body, and the floor it meets.
    const wall = second.find((face) => face.kind === "cylinder")!;
    expect(wall).toMatchObject({ radius: 2, at: [80, 10, 3], reversed: true });
    expect(wall.meets.every((j) => j < second.length)).toBe(true);
  });

  it("are all of them for no range, none for a part read without faces, and refused for a range across a face", () => {
    expect(facesInRange(twoFaces, null)).toBe(twoFaces);
    expect(facesInRange(undefined, [0, 3])).toBeUndefined();
    expect(facesInRange(twoFaces, [1, two.starts[1]])).toBeUndefined();
  });
});

describe("a part kept with its faces", () => {
  const part = (faces?: unknown) => ({ triangles: new Float32Array(point.triangles * 9), size: [60, 40, 10], bodies: 1, kinds: { plane: 6 }, ...(faces !== undefined ? { faces } : {}) });

  it("is a part with faces and without them, as one kept before the reader gave faces", () => {
    expect(isPart(part(pointFaces))).toBe(true);
    expect(isPart(part())).toBe(true);
  });

  it("is used without faces that do not fit its triangles, and said to have had them set aside, so that it is not read again and again", () => {
    const past = copy(pointFaces);
    past[past.length - 1].count += 1;
    const usable = usablePart(part(past))!;
    expect(usable.faces).toBeUndefined();
    expect(usable.facesSetAside).toBe(true);
    expect(isPart(usable)).toBe(true);
    expect(usablePart(part(pointFaces))!.faces).toBe(pointFaces);
    expect(usablePart({ triangles: new Float32Array(4), size: [1, 1, 1], bodies: 1, kinds: {}, faces: [] })).toBeUndefined();
    expect(usablePart(null)).toBeUndefined();
  });

  it("is none with faces that do not fit its triangles", () => {
    const past = copy(pointFaces);
    past[past.length - 1].count += 1;
    expect(isPart(part(past))).toBe(false);
    expect(isPart(part("faces"))).toBe(false);
    const both = { ...part(twoFaces), triangles: new Float32Array(two.triangles * 9), bodies: 2, starts: two.starts };
    expect(isPart(both)).toBe(true);
    // A second body that begins inside a face.
    expect(isPart({ ...both, starts: [0, two.starts[1] + 1] })).toBe(false);
  });
});

describe("what the core is handed of one body of a file with several", () => {
  it("is that body's triangles and faces, `first` from 0 and every `meets` within its own faces", () => {
    const triangles = new Float32Array(two.triangles * 9).map((_, i) => i);
    const handed = partInRange({ triangles, faces: twoFaces }, [two.starts[1], two.triangles]);
    expect(handed.setAside).toBe(false);
    expect(handed.part.triangles.length).toBe((two.triangles - two.starts[1]) * 9);
    expect(handed.part.triangles[0]).toBe(two.starts[1] * 9);
    const faces = handed.part.faces!;
    expect(faces[0].first).toBe(0);
    expect(faces.every((face) => face.meets.every((j) => j >= 0 && j < faces.length))).toBe(true);
    expect(areFaces(faces, two.triangles - two.starts[1])).toBe(true);
    // All of it for no range; a part without faces is handed none.
    expect(partInRange({ triangles, faces: twoFaces }, null).part.faces).toBe(twoFaces);
    expect(partInRange({ triangles }, [0, two.starts[1]])).toEqual({ part: { triangles: triangles.subarray(0, two.starts[1] * 9) }, setAside: false });
  });

  it("is the triangles alone, with the faces said to be set aside, where the faces do not fit the body", () => {
    const triangles = new Float32Array(two.triangles * 9);
    // The second body's faces are one triangle short: they do not tile it.
    const short = copy(twoFaces);
    short[short.length - 1].count -= 1;
    const handed = partInRange({ triangles, faces: short }, [two.starts[1], two.triangles]);
    expect(handed.setAside).toBe(true);
    expect(handed.part.faces).toBeUndefined();
    expect(handed.part.triangles.length).toBe((two.triangles - two.starts[1]) * 9);
    // A range that cuts across a face: the same.
    expect(partInRange({ triangles, faces: twoFaces }, [1, two.starts[1]]).setAside).toBe(true);
  });
});

describe("a kept part whose faces do not fit", () => {
  it("is used from the store without them, and not read again", async () => {
    const past = copy(pointFaces);
    past[past.length - 1].count += 1;
    const kept = { triangles: new Float32Array(point.triangles * 9), size: [60, 40, 10], bodies: 1, kinds: {}, faces: past };
    const read = vi.fn();
    const partOf = createParts(read, async () => new Uint8Array(1), { get: async () => kept as never, put: async () => undefined });
    const part = await partOf({ fingerprint: "a".repeat(64) });
    expect(read).not.toHaveBeenCalled();
    expect(part.faces).toBeUndefined();
    expect(part.facesSetAside).toBe(true);
  });

  it("is kept without them when the reader makes such faces, and said so", async () => {
    const past = copy(pointFaces);
    past[0].meets = [99];
    const putted: unknown[] = [];
    const partOf = createParts(async () => ({ triangles: new Float32Array(point.triangles * 9), size: [60, 40, 10], bodies: 1, kinds: {}, faces: past }) as never, async () => new Uint8Array(1), { get: async () => undefined, put: async (_f, p) => void putted.push(p) });
    const part = await partOf({ fingerprint: "a".repeat(64) });
    expect(part.facesSetAside).toBe(true);
    expect((putted[0] as { faces?: unknown }).faces).toBeUndefined();
  });
});
