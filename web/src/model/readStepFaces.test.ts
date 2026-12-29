// The reader itself, occt-wasm, on a part it makes: meshing its faces one by
// one first, to say how far the reading is, leaves the part as it was.

import { OcctKernel } from "occt-wasm";
import { describe, expect, it } from "vitest";
import { ANGLE, DEFLECTION } from "./reader";
import { readStep } from "./readStep";

/** A plate with a round hole, a boss and a rounded edge, written as STEP. */
function made(k: OcctKernel): ArrayBuffer {
  const solidOf = (shape: ReturnType<OcctKernel["makeBox"]>) => k.getSubShapes(shape, "solid")[0];
  let part = k.makeBoxFromCorners({ x: 0, y: 0, z: 0 }, { x: 40, y: 30, z: 10 });
  part = solidOf(k.cut(part, k.translate(k.makeCylinder(5, 10), 12, 15, 0)));
  part = solidOf(k.fuse(part, k.translate(k.makeCylinder(4, 6), 28, 15, 9)));
  part = solidOf(k.fillet(part, [k.getSubShapes(part, "edge")[0]], 2));
  return new TextEncoder().encode(k.exportStep(part)).buffer as ArrayBuffer;
}

describe("a part read with its faces meshed first", () => {
  it("is the same part, number for number", async () => {
    const k = await OcctKernel.init();
    const file = made(k);
    k.releaseAll();
    const options = { deflection: DEFLECTION, angle: ANGLE };
    const plain = readStep(k, file, options);
    k.releaseAll();
    const told: [number, number][] = [];
    const watched = readStep(k, file, options, (done, total) => told.push([done, total]));
    k.releaseAll();
    expect(told.length).toBeGreaterThan(6);
    expect(told.at(-1)).toEqual([told.length, told.length]);
    expect(watched.triangles.length).toBeGreaterThan(0);
    expect(watched).toEqual(plain);
  });
});
