// Makes the trial's test part with the reader's own modelling calls and
// writes it as STEP: test-part.step, the same in inches, and two-bodies.step.
import { writeFileSync } from "node:fs";
import { OcctKernel } from "occt-wasm";

const k = await OcctKernel.init();

const solidOf = (shape) => {
  const [solid] = k.getSubShapes(shape, "solid");
  if (!solid) throw new Error("no solid in " + k.describe(shape));
  return solid;
};
const box = (x0, y0, z0, x1, y1, z1) => k.makeBoxFromCorners({ x: x0, y: y0, z: z0 }, { x: x1, y: y1, z: z1 });
const cyl = (x, y, z0, z1, r) => k.translate(k.makeCylinder(r, z1 - z0), x, y, z0);
const cut = (a, b) => solidOf(k.cut(a, b));
const fuse = (a, b) => solidOf(k.fuse(a, b));

/** The ends of an edge. */
const ends = (edge) => k.getSubShapes(edge, "vertex").map((v) => k.vertexPosition(v));
const near = (a, b) => Math.abs(a - b) < 1e-6;
/** Edges all of whose ends pass `test`. */
const edgesWhere = (shape, test) =>
  k.getSubShapes(shape, "edge").filter((e) => {
    const p = ends(e);
    return p.length > 0 && p.every(test) && k.curveType(e) === "line";
  });

// A plate 80 by 60 by 12, its top at z = 12.
let part = box(0, 0, 0, 80, 60, 12);

// A pocket whose floor has a fillet: floor at z = 6, fillet of radius 2.
part = cut(part, box(8, 36, 6, 38, 54, 12));
const floorEdges = edgesWhere(
  part,
  (p) => near(p.z, 6) && p.x > 7 && p.x < 39 && p.y > 35 && p.y < 55,
);
console.log("floor edges to fillet:", floorEdges.length);
part = solidOf(k.fillet(part, floorEdges, 2));

// A pocket with an island: floor at z = 7, a boss in it up to z = 10.
part = cut(part, box(8, 8, 7, 38, 30, 12));
part = fuse(part, box(20, 16, 7, 26, 22, 10));

// A round pocket with a drafted wall: radius 6 at its floor (z = 7), 8 at the top.
part = cut(part, k.translate(k.makeCone(6, 8, 5), 54, 45, 7));

// A counterbore over a hole right through.
part = cut(part, cyl(54, 20, 8, 12, 5));
part = cut(part, cyl(54, 20, 0, 12, 2.5));

// A blind hole with a flat bottom, and one with a drill's point (118 degrees).
part = cut(part, cyl(45, 32, 4, 12, 3));
const point = 2 / Math.tan((59 * Math.PI) / 180);
part = cut(part, cyl(64, 32, 6, 12, 2));
part = cut(part, k.translate(k.makeCone(0, 2, point), 64, 32, 6 - point));

// A step open to the side: from x = 70 on the top is at z = 8.
part = cut(part, box(70, 0, 8, 80, 60, 12));

// A bevel 2 wide on the top edge along y = 0, and a rounding of radius 3
// on the top edge along x = 0.
const bevelEdge = edgesWhere(part, (p) => near(p.z, 12) && near(p.y, 0));
const roundEdge = edgesWhere(part, (p) => near(p.z, 12) && near(p.x, 0));
console.log("edges to bevel:", bevelEdge.length, "to round:", roundEdge.length);
part = solidOf(k.chamfer(part, bevelEdge, 2));
const roundAgain = edgesWhere(part, (p) => near(p.z, 12) && near(p.x, 0));
part = solidOf(k.fillet(part, roundAgain, 3));

console.log("valid:", k.isValid(part), "volume:", k.getVolume(part).toFixed(3));
console.log("faces:", k.subShapeCount(part, "face"), "edges:", k.subShapeCount(part, "edge"));
const step = k.exportStep(part);
writeFileSync("test-part.step", step);
// The same part written in inches: it must read back in millimetres.
writeFileSync("test-part-inch.step", k.exportStep(part, { unit: "inch" }));
console.log("test-part.step:", step.length, "bytes");

// The same part with a second body beside it.
const both = k.makeCompound([part, box(90, 0, 0, 110, 20, 8)]);
const two = k.exportStep(both);
writeFileSync("two-bodies.step", two);
console.log("two-bodies.step:", two.length, "bytes");
