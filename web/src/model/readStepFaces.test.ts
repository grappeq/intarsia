// The reader itself, occt-wasm, on parts it makes with curved faces that meet
// in curves: read with somebody told how far it is, a part is the same as
// read without. With its faces meshed one by one first, to have more to tell,
// the ellipsoid and the ball had cracks where their faces meet.

import { OcctKernel, type ShapeHandle } from "occt-wasm";
import { describe, expect, it } from "vitest";
import { ANGLE, DEFLECTION } from "./reader";
import { readStep } from "./readStep";

const PARTS: Record<string, (k: OcctKernel) => ShapeHandle> = {
  "an ellipsoid with a ball taken out": (k) => k.cut(k.makeEllipsoid(30, 12, 8), k.translate(k.makeSphere(9), 10, 4, 6)),
  "a ball cut to a box": (k) => k.common(k.makeSphere(20), k.translate(k.makeBox(30, 30, 30), -12, -15, -10)),
  "a plate with a round hole": (k) => k.cut(k.makeBox(40, 30, 10), k.translate(k.makeCylinder(5, 10), 12, 15, 0)),
};

describe("a part read with somebody told how far it is", () => {
  it.each(Object.keys(PARTS))("is the same part: %s", async (name) => {
    const k = await OcctKernel.init();
    const file = new TextEncoder().encode(k.exportStep(k.getSubShapes(PARTS[name](k), "solid")[0])).buffer as ArrayBuffer;
    k.releaseAll();
    const options = { deflection: DEFLECTION, angle: ANGLE };
    const plain = readStep(k, file, options);
    k.releaseAll();
    const watched = readStep(k, file, options, () => {});
    k.releaseAll();
    expect(watched).toEqual(plain);
  });
});
