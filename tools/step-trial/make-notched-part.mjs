// Makes a plate with a long slot right through it and notches along the slot,
// their floors part-way down and open to it, and writes it as STEP:
// notched-part.step. For the levels of a part that are kept as pieces: the
// notches are the only floors of their height and lie apart, so each is a level
// of its own, and so is what lies over the slot at their height; and a
// shallower pocket apart from them.
//
//   plate            110 x 50 x 10, its top at z = 10
//   long slot        96 x 12, right through, x 7 to 103, y 19 to 31
//   notches          14 of 3 x 5, 4 deep (floor at z = 6): seven on each long
//                    side of the slot, 12 apart, open to it by their whole width
//   shallow pocket   22 x 7, 2 deep (floor at z = 8), apart from the rest
import { writeFileSync } from "node:fs";
import { OcctKernel } from "occt-wasm";

const k = await OcctKernel.init();

const solidOf = (shape) => {
  const [solid] = k.getSubShapes(shape, "solid");
  if (!solid) throw new Error("no solid in " + k.describe(shape));
  return solid;
};
const box = (x0, y0, z0, x1, y1, z1) => k.makeBoxFromCorners({ x: x0, y: y0, z: z0 }, { x: x1, y: y1, z: z1 });
const cut = (a, b) => solidOf(k.cut(a, b));

let part = box(0, 0, 0, 110, 50, 10);

// The long slot right through, and the notches on both its long sides.
part = cut(part, box(7, 19, -1, 103, 31, 11));
for (let i = 0; i < 7; i++) {
  const x = 19 + 12 * i;
  part = cut(part, box(x, 14, 6, x + 3, 19, 10));
  part = cut(part, box(x, 31, 6, x + 3, 36, 10));
}

// A shallower pocket of its own.
part = cut(part, box(8, 40, 8, 30, 47, 10));

console.log("valid:", k.isValid(part), "volume:", k.getVolume(part).toFixed(3));
console.log("faces:", k.subShapeCount(part, "face"), "edges:", k.subShapeCount(part, "edge"));
const step = k.exportStep(part);
writeFileSync("notched-part.step", step);
console.log("notched-part.step:", step.length, "bytes");
