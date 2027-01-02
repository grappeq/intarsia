// The STEP files the app writes itself: read by the app's own reader, and known again from their bytes alone.

import { OcctKernel } from "occt-wasm";
import { describe, expect, it } from "vitest";
import { withMade } from "./madeRead";
import { LEAST_MADE, madeBox, madeFault, madeShape, madeShown, madeWords, MOST_MADE, sizeShown, type MadeShape } from "./madeShape";
import { madeOfStep, stepOfMade } from "./madeStep";
import { usablePart } from "./parts";
import { ANGLE, DEFLECTION, type ReadPart } from "./reader";
import { readStep } from "./readStep";
import { readScaled } from "./scaledPart";

const cuboid = (width: number, height: number, tall: number): MadeShape => ({ kind: "cuboid", width, height, tall });
const cylinder = (diameter: number, tall: number): MadeShape => ({ kind: "cylinder", diameter, tall });

const CUBOIDS = [cuboid(0.1, 0.1, 0.1), cuboid(40, 30, 20), cuboid(12.345, 0.101, 7.777), cuboid(5000, 5000, 5000), cuboid(5000, 0.1, 12.345), cuboid(0.1, 5000, 0.1)];
const CYLINDERS = [cylinder(0.1, 0.1), cylinder(20, 30), cylinder(12.345, 0.101), cylinder(5000, 5000), cylinder(5000, 0.1), cylinder(0.1, 5000)];

describe("the sizes of a made shape", () => {
  it("are kept to a thousandth, between 0.1 and 5000", () => {
    expect(madeShape("cuboid", { width: 12.3456, height: 30, tall: 2, diameter: 9 })).toEqual(cuboid(12.346, 30, 2));
    expect(madeFault(cuboid(LEAST_MADE, MOST_MADE, 1))).toBeNull();
    expect(madeFault(cuboid(0.09, 1, 1))).toContain("at least 0.1 mm");
    expect(madeFault(cylinder(5001, 1))).toContain("at most 5000 mm");
    expect(madeFault(cylinder(1, NaN))).toContain("not given");
    expect(madeFault(madeShape("cylinder", { tall: 3 }))).toContain("Diameter");
    expect(() => stepOfMade(cuboid(0, 1, 1))).toThrow("at least");
  });

  it("are what a made part is said to measure, as it stands, not the box round its triangles", () => {
    const part = { size: [30, 29.991, 18] as [number, number, number], up: "+z" as const };
    expect(sizeShown(part, cylinder(30, 18))).toEqual([30, 30, 18]);
    expect(sizeShown({ ...part, up: "+x", scale: 2 }, cylinder(30, 18))).toEqual([36, 60, 60]);
    expect(sizeShown({ ...part, tilt: [30, 0] }, cylinder(30, 18))).toEqual(part.size);
    expect(sizeShown(part, undefined)).toEqual(part.size);
  });

  it("have a box, and are shown at a part's scale", () => {
    expect(madeBox(cylinder(20, 30))).toEqual([20, 20, 30]);
    expect(madeShown(cuboid(40, 30, 20), 1.5)).toEqual(cuboid(60, 45, 30));
    expect(madeShown(cylinder(20, 30))).toEqual(cylinder(20, 30));
    expect(madeWords(cylinder(20, 30))).toBe("⌀20 × 30 mm");
  });
});

describe("a made shape's STEP file", () => {
  const text = (bytes: Uint8Array) => new TextDecoder().decode(bytes);

  it("is the same to the byte every time, and known again", () => {
    for (const shape of [...CUBOIDS, ...CYLINDERS]) {
      const bytes = stepOfMade(shape);
      expect(stepOfMade(shape)).toEqual(bytes);
      expect(madeOfStep(bytes)).toEqual(shape);
    }
    expect(text(stepOfMade(cuboid(40, 30, 20)))).toContain("FILE_DESCRIPTION(('Intarsia cuboid 40 x 30 x 20 mm'),'2;1');");
    expect(text(stepOfMade(cylinder(20, 30)))).toContain("'Intarsia cylinder 20 x 30 mm'");
  });

  // A made shape is known again by its file's bytes alone (madeOfStep writes it anew and compares): a change of one byte in what is
  // written stops every shape made before from being resized. If this fails, keep reading the old form as well as the new.
  it("is written as it was before, to the byte", async () => {
    const { createHash } = await import("node:" + "crypto");
    const hash = (shape: MadeShape) => createHash("sha256").update(stepOfMade(shape)).digest("hex");
    expect([hash(cuboid(40, 30, 20)), hash(cylinder(20, 30))]).toEqual(["258b42cade47136d4d244cf55d1bbf19b4856832a90b238bbf90752633c92b3a", "64376f2d16b6c62e12d815e00863a86f235b6a49c1f17e71b47082a9e9b1df0f"]);
  });

  it("is not taken for ours once anyone has changed it", () => {
    const bytes = stepOfMade(cuboid(40, 30, 20));
    const changed = (of: string, to: string) => new TextEncoder().encode(text(bytes).replace(of, to));
    expect(madeOfStep(changed("(20.,15.,0.)", "(21.,15.,0.)"))).toBeNull();
    expect(madeOfStep(changed("cuboid 40 x", "cuboid 41 x"))).toBeNull();
    expect(madeOfStep(changed("END-ISO-10303-21;\n", "END-ISO-10303-21;\n\n"))).toBeNull();
    expect(madeOfStep(changed("40 x 30 x 20", "40 x 30"))).toBeNull();
    expect(madeOfStep(changed("40 x", "9999 x"))).toBeNull();
    expect(madeOfStep(new TextEncoder().encode("ISO-10303-21;"))).toBeNull();
  });

  it("says its sizes on the part read, of the file and not of the scale, and through the kept parts", async () => {
    const whole: ReadPart = { triangles: new Float32Array(9).fill(1), size: [40, 30, 20], bodies: 1, kinds: {} };
    const read = withMade(readScaled(async () => whole));
    const part = await read(stepOfMade(cuboid(40, 30, 20)), 2);
    expect(part.size).toEqual([80, 60, 40]);
    expect(part.made).toEqual(cuboid(40, 30, 20));
    expect(usablePart(structuredClone(part))?.made).toEqual(cuboid(40, 30, 20));
    expect("made" in (await read(new Uint8Array(4), 1))).toBe(false);
  });
});

describe("a made shape's file, by the reader", async () => {
  const k = await OcctKernel.init();
  const read = (bytes: Uint8Array) => {
    const buffer = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
    const part = readStep(k, buffer, { deflection: DEFLECTION, angle: ANGLE });
    const shape = k.importStep(buffer);
    const facts = { solids: k.subShapeCount(shape, "solid"), valid: k.isValid(shape), volume: k.getVolume(shape), box: k.getBoundingBox(shape) };
    k.releaseAll();
    return { part, ...facts };
  };
  const near = (a: number, b: number) => expect(Math.abs(a - b)).toBeLessThanOrEqual(Math.max(1e-6, Math.abs(b) * 1e-6));

  it.each(CUBOIDS)("is one solid box of six planes: %o", (shape) => {
    if (shape.kind !== "cuboid") return;
    const { width: w, height: h, tall: t } = shape;
    const got = read(stepOfMade(shape));
    expect([got.solids, got.valid]).toEqual([1, true]);
    expect(got.part.kinds).toEqual({ plane: 6 });
    near(got.volume, w * h * t);
    // The box the reader works out is a hair wider than the solid.
    [got.box.xmin, got.box.ymin, got.box.zmin, got.box.xmax, got.box.ymax, got.box.zmax].forEach((v, i) => expect(v).toBeCloseTo([-w / 2, -h / 2, 0, w / 2, h / 2, t][i], 5));
    // Each face looks out of the part, as its normal says.
    const out = got.part.faces!.map((face) => face.normal!.map((v) => (face.reversed ? -v : v) + 0).join(","));
    expect(out.sort()).toEqual(["-1,0,0", "0,-1,0", "0,0,-1", "0,0,1", "0,1,0", "1,0,0"]);
  });

  it.each(CYLINDERS)("is one solid cylinder of a side and two planes: %o", (shape) => {
    if (shape.kind !== "cylinder") return;
    const { diameter: d, tall: t } = shape;
    const got = read(stepOfMade(shape));
    expect([got.solids, got.valid]).toEqual([1, true]);
    expect(got.part.kinds).toEqual({ cylinder: 1, plane: 2 });
    near(got.volume, (Math.PI * d * d * t) / 4);
    [got.box.xmin, got.box.ymin, got.box.zmin, got.box.xmax, got.box.ymax, got.box.zmax].forEach((v, i) => expect(v).toBeCloseTo([-d / 2, -d / 2, 0, d / 2, d / 2, t][i], 5));
    const side = got.part.faces!.find((face) => face.kind === "cylinder")!;
    expect(side.reversed).toBe(false);
    near(side.radius!, d / 2);
    const ends = got.part.faces!.filter((face) => face.kind === "plane").map((face) => face.normal![2] * (face.reversed ? -1 : 1) + 0);
    expect(ends.sort()).toEqual([-1, 1]);
    got.part.size.forEach((v, i) => expect(Math.abs(v - [d, d, t][i])).toBeLessThan(0.01));
  });
});
