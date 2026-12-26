// Makes a part to be turned with a flat end mill of 3.175 mm and writes it as
// STEP: turned-part.step. The part's axis lies along X, at y = 0 and z = 0. For the
// outline along the bar (`crates/inlay-core/src/lathe`), whose tests make the same
// profile out of triangles.
//
//   low collar       radius 6, x 0 to 8, a square shoulder at 8
//   flat             5 from the axis on the low collar's top, x 2 to 6
//   neck             radius 4, x 8 to 18, a hole of 2.5 across it at x = 13
//   groove           as wide as the mill, x 23 to 26.175, radius 4 at its floor
//   narrow groove    2 wide, x 31 to 33, radius 4.5 at its floor
//   cone             from radius 3 at x = 38 to 5.5 at x = 48
//   domed end        a half ball of radius 5.5 about x = 52.5, its tip at x = 58
//   all else         radius 6
import { writeFileSync } from "node:fs";
import { OcctKernel } from "occt-wasm";

const k = await OcctKernel.init();

const solidOf = (shape) => {
  const [solid] = k.getSubShapes(shape, "solid");
  if (!solid) throw new Error("no solid in " + k.describe(shape));
  return solid;
};
const at = (x, z) => ({ x, y: 0, z });
const cut = (a, b) => solidOf(k.cut(a, b));

// Half the part cut along its axis: the outline, and back along the axis.
const outline = [
  [0, 0], [0, 6], [8, 6], [8, 4], [18, 4], [18, 6], [23, 6], [23, 4], [26.175, 4], [26.175, 6],
  [31, 6], [31, 4.5], [33, 4.5], [33, 6], [38, 6], [38, 3], [48, 5.5], [52.5, 5.5],
];
const edge = (a, b) => k.makeEdge(k.makeVertex(...a), k.makeVertex(...b));
const line = ([x0, z0], [x1, z1]) => edge([x0, 0, z0], [x1, 0, z1]);
const edges = outline.slice(1).map((p, i) => line(outline[i], p));
const lean = 5.5 * Math.SQRT1_2;
edges.push(k.makeArcEdge(at(52.5, 5.5), at(52.5 + lean, lean), at(58, 0)));
edges.push(line([58, 0], [0, 0]));
const half = k.makeFace(k.makeWire(edges));
let part = solidOf(k.revolve(half, { point: at(0, 0), direction: { x: 1, y: 0, z: 0 } }, 2 * Math.PI));

// The flat, and the hole through the neck along y.
part = cut(part, k.makeBoxFromCorners({ x: 2, y: -7, z: 5 }, { x: 6, y: 7, z: 7 }));
const along = k.rotate(k.makeCylinder(1.25, 12), { point: at(0, 0), direction: { x: 1, y: 0, z: 0 } }, -Math.PI / 2);
part = cut(part, k.translate(along, 13, -6, 0));

console.log("valid:", k.isValid(part), "volume:", k.getVolume(part).toFixed(3));
console.log("faces:", k.subShapeCount(part, "face"), "edges:", k.subShapeCount(part, "edge"));
const step = k.exportStep(part);
writeFileSync("turned-part.step", step);
console.log("turned-part.step:", step.length, "bytes");
