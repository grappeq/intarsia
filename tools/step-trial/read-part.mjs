// Reads a STEP file with the reader and lists what the plan needs of it:
// bodies, faces with kind and numbers, edges with theirs and the faces each
// lies between, triangles per face, and the features of the plan's table.
// Writes <out>.tris (nine f32 per triangle, turned so that up is +Z and
// stood on z = 0), <out>.faces (one i32 per triangle: its face) and
// <out>.json, in the folder it is run from.
//
//   node read-part.mjs <file.step> <out> [up: auto|+z|-z|+y|-y|+x|-x] [deflection] [--faces] [--edges]
import { readFileSync, writeFileSync } from "node:fs";
import { performance } from "node:perf_hooks";
import { OcctKernel } from "occt-wasm";

const args = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const showFaces = process.argv.includes("--faces");
const showEdges = process.argv.includes("--edges");
const [file, name, upArg = "auto", deflectionArg = "0.01"] = args;
const deflection = Number(deflectionArg);
const mb = (n) => (n / 1048576).toFixed(1) + " MB";
// A number without the zeros after its last decimal that says anything.
const f = (n, d = 3) => String(Number((Math.abs(n) < 5e-10 ? 0 : n).toFixed(d)));
const v3 = (p) => `(${f(p.x)}, ${f(p.y)}, ${f(p.z)})`;
const HASH = 2147483647;
const NEAR = 1e-4;

const before = process.memoryUsage().rss;
let t = performance.now();
const k = await OcctKernel.init();
console.log(`init: ${(performance.now() - t).toFixed(0)} ms, memory +${mb(process.memoryUsage().rss - before)}`);

const text = readFileSync(file, "utf8");
// The unit the file is written in, from its own text. The reader gives
// millimetres whatever it is.
const named = /CONVERSION_BASED_UNIT\s*\(\s*'([^']+)'/.exec(text)?.[1];
const si = /SI_UNIT\s*\(\s*(\.[A-Z]+\.|\$)\s*,\s*\.METRE\.\s*\)/.exec(text)?.[1];
const unit = named ? named.toLowerCase() : si === ".MILLI." ? "mm" : si === ".CENTI." ? "cm" : si === "$" ? "m" : si ? si : "not found";
t = performance.now();
const shape = k.importStep(text);
console.log(`read ${(text.length / 1024).toFixed(0)} KB in ${(performance.now() - t).toFixed(0)} ms: ${k.getShapeType(shape)}, valid ${k.isValid(shape)}`);
const solids = k.getSubShapes(shape, "solid");
const bb = k.getBoundingBox(shape);
const size = { x: bb.xmax - bb.xmin, y: bb.ymax - bb.ymin, z: bb.zmax - bb.zmin };
console.log(`the file's unit: ${unit}; bodies: ${solids.length}; size as read ${f(size.x, 2)} x ${f(size.y, 2)} x ${f(size.z, 2)} mm in the file's x, y, z`);

// Which way is up. Left to itself: along the part's thinnest side.
let up = upArg;
let tie = false;
if (up === "auto") {
  const sides = Object.entries(size).sort((a, b) => a[1] - b[1]);
  up = "+" + sides[0][0];
  tie = sides[1][1] - sides[0][1] < 1e-6;
}
const TURN = {
  "+z": (p) => ({ x: p.x, y: p.y, z: p.z }),
  "-z": (p) => ({ x: p.x, y: -p.y, z: -p.z }),
  "+y": (p) => ({ x: p.x, y: -p.z, z: p.y }),
  "-y": (p) => ({ x: p.x, y: p.z, z: -p.y }),
  "+x": (p) => ({ x: -p.z, y: p.y, z: p.x }),
  "-x": (p) => ({ x: p.z, y: p.y, z: -p.x }),
};
const turn = TURN[up];
if (!turn) throw new Error(`up is one of auto, ${Object.keys(TURN).join(", ")}`);
console.log(`up: ${up}${upArg === "auto" ? (tie ? " (one of two sides as thin: the first)" : " (the thinnest side)") : ""}`);

const faces = k.getSubShapes(shape, "face");
const edges = k.getSubShapes(shape, "edge");
const faceOf = new Map(faces.map((face, i) => [k.hashCode(face, HASH), i]));
if (faceOf.size !== faces.length) console.log(`WARNING: ${faces.length} faces have ${faceOf.size} hashes between them; faces will be mixed up`);

// Triangles, by face, turned.
t = performance.now();
const mesh = k.meshShape(shape, { linearDeflection: deflection, angularDeflection: 0.1 });
const meshMs = performance.now() - t;
const faceOfTriangle = new Int32Array(mesh.triangleCount).fill(-1);
let matched = 0;
for (let g = 0; g < mesh.faceCount; g++) {
  // Start and count are in entries of `indices`, three to a triangle.
  const [start, count, hash] = [mesh.faceGroups[g * 3] / 3, mesh.faceGroups[g * 3 + 1] / 3, mesh.faceGroups[g * 3 + 2]];
  const face = faceOf.get(hash);
  if (face !== undefined) matched++;
  for (let i = start; i < start + count; i++) faceOfTriangle[i] = face ?? -1;
}
const tris = new Float32Array(mesh.triangleCount * 9);
let low = Infinity;
for (let i = 0; i < mesh.triangleCount; i++)
  for (let c = 0; c < 3; c++) {
    const p = mesh.indices[i * 3 + c] * 3;
    const q = turn({ x: mesh.positions[p], y: mesh.positions[p + 1], z: mesh.positions[p + 2] });
    tris.set([q.x, q.y, q.z], i * 9 + c * 3);
    low = Math.min(low, q.z);
  }
// Stand the part on z = 0.
for (let i = 2; i < tris.length; i += 3) tris[i] -= low;
/** A point of the file as it lies once the part is turned and stood. */
const place = (p) => {
  const q = turn(p);
  return { x: q.x, y: q.y, z: q.z - low };
};
console.log(
  `faces ${faces.length}, edges ${edges.length}; triangles at ${deflection} mm: ${mesh.triangleCount} in ${meshMs.toFixed(0)} ms; groups matched to faces ${matched} of ${mesh.faceCount}`,
);

// What each face's triangles say: where it lies in height, how steep it is.
const seen = faces.map(() => ({ zmin: Infinity, zmax: -Infinity, steepest: 0, up: 0, down: 0, count: 0 }));
for (let i = 0; i < mesh.triangleCount; i++) {
  const s = seen[faceOfTriangle[i]];
  if (!s) continue;
  const [ax, ay, az, bx, by, bz, cx, cy, cz] = tris.subarray(i * 9, i * 9 + 9);
  s.count++;
  s.zmin = Math.min(s.zmin, az, bz, cz);
  s.zmax = Math.max(s.zmax, az, bz, cz);
  const n = [(by - ay) * (cz - az) - (bz - az) * (cy - ay), (bz - az) * (cx - ax) - (bx - ax) * (cz - az), (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)];
  const len = Math.hypot(...n);
  if (len < 1e-12) continue;
  const nz = n[2] / len;
  s.steepest = Math.max(s.steepest, Math.abs(nz));
  if (nz > 1e-4) s.up += len / 2;
  if (nz < -1e-4) s.down += len / 2;
}

// Which faces each edge lies between.
const edgeFaces = new Map();
faces.forEach((face, i) => {
  for (const edge of k.getSubShapes(face, "edge")) {
    const h = k.hashCode(edge, HASH);
    if (!edgeFaces.has(h)) edgeFaces.set(h, new Set());
    edgeFaces.get(h).add(i);
  }
});
const neighbours = faces.map(() => new Set());
for (const set of edgeFaces.values()) for (const a of set) for (const b of set) if (a !== b) neighbours[a].add(b);

const ONE = 1 - 1e-9;
const listed = faces.map((face, i) => {
  const data = k.surfaceData(face);
  const reversed = k.shapeOrientation(face) === "reversed";
  const s = seen[i];
  const out = { i, kind: data.kind, area: k.getSurfaceArea(face), z: [s.zmin, s.zmax], neighbours: [...neighbours[i]] };
  if (s.count === 0) {
    out.what = "no triangles";
    out.z = [NaN, NaN];
    return out;
  }
  // Upright is told from the triangles, whatever the kind: a wall along a
  // spline is as upright as one along a line.
  const upright = s.steepest < 1e-4;
  const facesUp = s.up > s.down;
  if (data.kind === "plane") {
    // The face's own normal: the surface's, turned when the face is reversed.
    const n0 = turn(data.normal);
    const n = reversed ? { x: -n0.x, y: -n0.y, z: -n0.z } : n0;
    out.normal = n;
    // The triangles must agree with the reader about which way it faces.
    if (Math.abs(n.z) > 1e-3 && n.z > 0 !== facesUp) out.disagrees = true;
    if (n.z > ONE) (out.what = "floor"), (out.height = s.zmax);
    else if (n.z < -ONE) (out.what = "underside"), (out.height = s.zmax);
    else if (Math.abs(n.z) < 1e-9) out.what = "wall";
    else (out.what = n.z > 0 ? "slope" : "slope, facing down"), (out.offUpright = 90 - (Math.acos(Math.abs(n.z)) * 180) / Math.PI);
  } else if (["cylinder", "cone", "torus", "sphere"].includes(data.kind)) {
    const axis = turn(data.axis);
    const alongUp = Math.abs(axis.z) > ONE;
    const level = Math.abs(axis.z) < 1e-9;
    const uv = k.uvBounds(face);
    out.sweep = ((uv.uMax - uv.uMin) * 180) / Math.PI;
    // A face whose outside is the side of the axis is hollow: a hole, a
    // floor's fillet. For these surfaces that is a reversed face.
    out.hollow = reversed;
    out.at = place(data.location);
    if (data.kind === "cylinder") {
      out.radius = data.radius;
      out.what = alongUp ? (reversed ? "hole wall" : "round wall") : level ? (reversed ? (facesUp ? "fillet" : "fillet, facing down") : facesUp ? "rounding" : "rounding, facing down") : "cylinder, tilted";
    } else if (data.kind === "cone") {
      out.halfAngle = (data.semiAngle * 180) / Math.PI;
      out.what = alongUp ? (facesUp ? (reversed ? "cone in a hole" : "cone on a boss") : "cone, facing down") : "cone, tilted";
    } else if (data.kind === "torus") {
      out.radius = data.minorRadius;
      out.what = alongUp ? (facesUp ? (reversed ? "fillet round a curve" : "rounding round a curve") : "torus, facing down") : "torus, tilted";
    } else {
      out.radius = data.radius;
      out.what = "sphere";
    }
  } else {
    out.what = upright ? "wall along a free curve" : facesUp ? "free surface" : "free surface, facing down";
  }
  return out;
});
const disagree = listed.filter((s) => s.disagrees);
if (disagree.length) console.log(`WARNING: ${disagree.length} flat or sloping faces face the other way by their triangles: ${disagree.map((s) => s.i).join(", ")}`);

if (showFaces) {
  console.log("\n  #  kind      what                      z from..to       area    numbers");
  for (const s of listed) {
    const numbers = [];
    if (s.offUpright !== undefined) numbers.push(`${f(s.offUpright, 2)} deg off upright`);
    if (s.radius !== undefined) numbers.push(`r ${f(s.radius)}`);
    if (s.halfAngle !== undefined) numbers.push(`half angle ${f(s.halfAngle, 2)} deg`);
    if (s.sweep !== undefined) numbers.push(`${f(s.sweep, 1)} deg round`);
    numbers.push(`meets ${s.neighbours.join(" ")}`);
    console.log(`${String(s.i).padStart(3)}  ${s.kind.padEnd(8)}  ${s.what.padEnd(24)}  ${(f(s.z[0]) + ".." + f(s.z[1])).padEnd(15)}  ${f(s.area, 2).padStart(8)}  ${numbers.join(", ")}`);
  }
}

// Edges: kind, numbers, and the faces each lies between.
const curveKinds = new Map();
const between = new Map();
if (showEdges) console.log("\n  #  kind     faces    numbers");
edges.forEach((edge, i) => {
  const kind = k.curveType(edge);
  curveKinds.set(kind, (curveKinds.get(kind) ?? 0) + 1);
  const lies = [...(edgeFaces.get(k.hashCode(edge, HASH)) ?? [])];
  between.set(lies.length, (between.get(lies.length) ?? 0) + 1);
  if (!showEdges) return;
  const ends = k.getSubShapes(edge, "vertex").map((v) => v3(place(k.vertexPosition(v))));
  const data = k.curveData(edge);
  let numbers = `length ${f(k.curveLength(edge))}`;
  if (kind === "line") numbers = `from ${ends[0]} to ${ends[1] ?? ends[0]}`;
  else if (kind === "circle") numbers = `centre ${v3(place(data.center))}, r ${f(data.radius)}, ${f(((data.last - data.first) * 180) / Math.PI, 1)} deg`;
  else if (kind === "ellipse") numbers = `centre ${v3(place(data.center))}, radii ${f(data.majorRadius)} and ${f(data.minorRadius)}`;
  console.log(`${String(i).padStart(3)}  ${kind.padEnd(7)}  ${lies.join(" ").padEnd(7)}  ${numbers}`);
});

// The features of the plan's table.
const top = Math.max(...listed.filter((s) => s.what !== "no triangles").map((s) => s.z[1]));
const by = (what) => listed.filter((s) => s.what === what);
const total = (list) => list.reduce((a, s) => a + s.area, 0);
console.log(`\nheight ${f(top)} mm. Features, with up as chosen:`);

const floors = new Map();
for (const s of by("floor")) {
  const key = f(s.height, 3);
  floors.set(key, (floors.get(key) ?? 0) + s.area);
}
console.log("  floors (flat, facing up; some may lie under an overhang, which the core leaves out), by height:");
console.log("    " + ([...floors].sort((a, b) => a[0] - b[0]).map(([h, a]) => `${h}: ${f(a, 1)} mm2`).join("; ") || "none"));

// A hole's wall may come as one face or as several round the same axis.
const round = new Map();
for (const s of by("hole wall")) {
  const key = [f(s.at.x, 3), f(s.at.y, 3), f(s.radius, 4), f(s.z[0], 3), f(s.z[1], 3)].join(" ");
  if (!round.has(key)) round.set(key, { radius: s.radius, z: s.z, sweep: 0, faces: [] });
  const hole = round.get(key);
  hole.sweep += s.sweep;
  hole.faces.push(s);
}
const corners = [];
for (const hole of round.values()) {
  if (hole.sweep < 359.9) {
    corners.push(...hole.faces);
    continue;
  }
  const meets = [...new Set(hole.faces.flatMap((s) => s.neighbours))].map((j) => listed[j]);
  const at = (h, z) => h !== undefined && Math.abs(h - z) < NEAR;
  // A face that faces down at its upper end closes it from above: an
  // underside, or the point of a hole drilled from the other side. An
  // underside at its lower end is where it runs out into something wider.
  const closedAbove = meets.some(
    (n) => (n.what === "underside" && at(n.height, hole.z[1])) || (n.what.endsWith("facing down") && n.z[0] >= hole.z[1] - NEAR),
  );
  const floor = meets.find((n) => n.what === "floor" && at(n.height, hole.z[0]));
  const cone = meets.find((n) => n.kind === "cone" && n.z[1] <= hole.z[0] + NEAR);
  const widens = meets.some((n) => n.what === "underside" && at(n.height, hole.z[0]));
  const holed = floor && floor.neighbours.some((j) => listed[j].what === "hole wall" && at(listed[j].z[1], hole.z[0]) && listed[j].radius < hole.radius);
  const bottom = closedAbove
    ? "closed above: it opens downward, out of reach in this setup"
    : hole.z[0] < NEAR
      ? "through"
      : floor
        ? holed
          ? "flat bottom with a narrower hole in it"
          : "flat bottom"
        : cone
          ? `a point of ${f(2 * cone.halfAngle, 1)} deg`
          : widens
            ? "runs out into a wider hole below"
            : "?";
  console.log(`  hole: diameter ${f(2 * hole.radius)}, from ${f(hole.z[1])} down to ${f(hole.z[0])}, ${bottom}${hole.faces.length > 1 ? ` (${hole.faces.length} faces)` : ""}`);
}
if (corners.length) console.log(`  round inner corners and slots' ends (hollow, upright, part of a circle): ${corners.length}, radii ${[...new Set(corners.map((s) => f(s.radius, 2)))].join(", ")}`);
const walls = [...by("wall"), ...by("wall along a free curve"), ...by("round wall")];
console.log(`  upright walls: ${walls.length} faces (${by("wall along a free curve").length} along free curves), ${f(total(walls), 0)} mm2`);
const some = (list, each) => list.slice(0, 6).map(each).join("; ") + (list.length > 6 ? `; and ${list.length - 6} more` : "");
const slopes = by("slope");
// A slope's width seen from above, from how far it rises and how it leans.
const wide = (s) => (s.z[1] - s.z[0]) * Math.tan((s.offUpright * Math.PI) / 180);
if (slopes.length) console.log(`  slopes facing up (bevels and drafted walls): ${slopes.length}: ${some(slopes, (s) => `${f(s.offUpright, 1)} deg off upright, ${f(wide(s), 2)} wide, from ${f(s.z[1])} down to ${f(s.z[0])}`)}`);
const cones = [...by("cone in a hole"), ...by("cone on a boss")];
if (cones.length) console.log(`  cones facing up (drafts, points, countersinks): ${cones.length}: ${some(cones, (s) => `half angle ${f(s.halfAngle, 1)} deg, from ${f(s.z[1])} down to ${f(s.z[0])}`)}`);
for (const what of ["rounding", "fillet", "rounding round a curve", "fillet round a curve"]) {
  const list = by(what);
  if (list.length) console.log(`  ${what}: ${list.length}: ${some(list, (s) => `r ${f(s.radius, 2)}, from ${f(s.z[1])} down to ${f(s.z[0])}`)}`);
}
const free = by("free surface");
if (free.length) console.log(`  free surfaces facing up: ${free.length}, ${f(total(free), 0)} mm2`);
const tilted = listed.filter((s) => s.what.endsWith("tilted") || s.what === "sphere" || s.what === "no triangles");
if (tilted.length) console.log(`  tilted or other: ${tilted.length} (${[...new Set(tilted.map((s) => s.what))].join(", ")})`);
const down = listed.filter((s) => s.what === "underside" || s.what.endsWith("facing down"));
const notBottom = down.filter((s) => s.z[1] > NEAR);
console.log(`  facing down: ${down.length} faces, ${f(total(down), 0)} mm2; of them above the bottom, and so out of reach in this setup: ${notBottom.length} faces, ${f(total(notBottom), 0)} mm2`);
if (notBottom.length) console.log(`    those are: ${[...notBottom.reduce((m, s) => m.set(s.what, (m.get(s.what) ?? 0) + 1), new Map())].map(([w, n]) => `${n} ${w}`).join(", ")}`);
console.log("  edges by kind:", Object.fromEntries(curveKinds), "by how many faces each lies between:", Object.fromEntries(between));

writeFileSync(name + ".tris", Buffer.from(tris.buffer));
writeFileSync(name + ".faces", Buffer.from(faceOfTriangle.buffer));
writeFileSync(name + ".json", JSON.stringify({ up, top, unit, faces: listed }, null, 1));
console.log(`memory now ${mb(process.memoryUsage().rss)}`);
