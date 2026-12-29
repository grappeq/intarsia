// What the reader's worker makes of a STEP file: the part's triangles, body
// by body, and its faces, each with its run of triangles and its surface's
// numbers. Given the reader, OpenCASCADE as occt-wasm, rather than starting
// it, so that the same code reads a file in the worker and in a script that
// checks it outside the browser. Only types are imported: nothing here runs
// but what it is given.

import type { Mesh, OcctKernel, ShapeHandle, SurfaceData } from "occt-wasm";
import type { FaceKind, PartFace, ReadPart } from "./reader";

/** The bound hash codes are taken under, the same for the faces of a mesh's groups and for a shape's faces and edges. */
const HASH = 2147483647;

/** How the part is to be read: how far a triangle may lie off the true surface, mm, and how far the surface may turn from one to the next, radians. */
export interface ReadOptions {
  deflection: number;
  angle: number;
}

const KINDS: readonly FaceKind[] = ["plane", "cylinder", "cone", "torus", "sphere"];
const xyz = (v: { x: number; y: number; z: number }): [number, number, number] => [v.x, v.y, v.z];

/** A face's surface as the part says it: its kind and the numbers of that kind, in the file's axes and millimetres. */
function surfaceOf(data: SurfaceData, sweep: number): Omit<PartFace, "first" | "count" | "reversed" | "area" | "meets"> {
  switch (data.kind) {
    case "plane":
      return { kind: "plane", normal: xyz(data.normal) };
    case "cylinder":
      return { kind: "cylinder", axis: xyz(data.axis), at: xyz(data.location), radius: data.radius, sweep };
    case "cone":
      // The radius is the cone's at `at`, the point on its axis it is placed by.
      return { kind: "cone", axis: xyz(data.axis), at: xyz(data.location), radius: data.refRadius, semiAngle: data.semiAngle, sweep };
    case "torus":
      return { kind: "torus", axis: xyz(data.axis), at: xyz(data.location), radius: data.majorRadius, minor: data.minorRadius, sweep };
    case "sphere":
      return { kind: "sphere", at: xyz(data.location), radius: data.radius };
    default:
      return { kind: "other" };
  }
}

/**
 * The face groups of a body's mesh as runs of its triangles: from which triangle, how many, and the face's hash code. In occt-wasm
 * 5.18.6 a group's start and count are in entries of the mesh's indices, three to a triangle, though its typings call them
 * triangles: the reader's version is held to that one in package.json, and when it is raised this is to be checked again (see
 * readerName.ts). Null where the groups are not so: a start or a count that is not a whole number of triangles, or groups that do
 * not cover the indices one after the other; the faces are then left out, and never fractions of triangles handed on. A group
 * with no triangle is left out.
 */
export function groupsOf(mesh: Pick<Mesh, "faceGroups" | "faceCount" | "indices">): { start: number; count: number; hash: number }[] | null {
  const groups = mesh.faceGroups ?? new Int32Array(0);
  const n = mesh.faceCount ?? groups.length / 3;
  if (!Number.isInteger(n) || n * 3 > groups.length) return null;
  const out: { start: number; count: number; hash: number }[] = [];
  let next = 0;
  for (let g = 0; g < n; g++) {
    const [start, length, hash] = [groups[g * 3], groups[g * 3 + 1], groups[g * 3 + 2]];
    if (start % 3 !== 0 || length % 3 !== 0 || length < 0 || start !== next) return null;
    next = start + length;
    if (length > 0) out.push({ start: start / 3, count: length / 3, hash });
  }
  return next === mesh.indices.length ? out : null;
}

/**
 * Whether a face looks against its surface's own normal, as docs/formats.md has it, told from the mesh's normals at its corners,
 * which look out of the part: against a plane's `normal`, towards a cylinder's or a cone's axis, towards the middle of a torus's
 * tube, towards a sphere's centre. So it holds whatever the surface's frame, as of a part mirrored by its placing in the file,
 * where the face's orientation alone would say the other way. Where the mesh says nothing, the face's orientation is taken.
 */
export function looksAgainst(surface: Partial<PartFace>, mesh: Pick<Mesh, "positions" | "normals" | "indices">, start: number, count: number, orientation: boolean): boolean {
  const own = (p: [number, number, number]): [number, number, number] | null => {
    if (surface.kind === "plane" && surface.normal) return surface.normal;
    if (!surface.at) return null;
    const d: [number, number, number] = [p[0] - surface.at[0], p[1] - surface.at[1], p[2] - surface.at[2]];
    if (surface.kind === "sphere") return d;
    if (!surface.axis) return null;
    const a = surface.axis;
    const along = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    const radial: [number, number, number] = [d[0] - along * a[0], d[1] - along * a[1], d[2] - along * a[2]];
    if (surface.kind === "cylinder" || surface.kind === "cone") return radial;
    if (surface.kind === "torus" && surface.radius !== undefined) {
      // From the middle of the tube, the circle of the large radius round the axis.
      const r = Math.hypot(...radial);
      if (r === 0) return null;
      const centre = radial.map((v) => (v / r) * surface.radius!);
      return [d[0] - centre[0], d[1] - centre[1], d[2] - centre[2]];
    }
    return null;
  };
  let sum = 0;
  for (let i = start * 3; i < (start + count) * 3; i++) {
    const v = mesh.indices[i] * 3;
    const n = [mesh.normals[v], mesh.normals[v + 1], mesh.normals[v + 2]];
    const o = own([mesh.positions[v], mesh.positions[v + 1], mesh.positions[v + 2]]);
    if (o) sum += o[0] * n[0] + o[1] * n[1] + o[2] * n[2];
  }
  return sum === 0 || !Number.isFinite(sum) ? orientation : sum < 0;
}

/**
 * The faces of one body, as its mesh has them: one to each of the mesh's face groups that has triangles, in the order of its
 * triangles, with `first` counted from `firstTriangle`, the body's first triangle among the part's, and `meets` from `firstFace`,
 * the body's first face among the part's. A face is known by its hash code, which its group gives; one the body's faces do not
 * have is a face of kind "other" with nothing more said of it. Null where the mesh's groups are not as `groupsOf` takes them.
 */
export function facesOfBody(k: OcctKernel, solid: ShapeHandle, mesh: Mesh, firstTriangle: number, firstFace: number): PartFace[] | null {
  const groups = groupsOf(mesh);
  if (!groups) return null;
  const handles = new Map<number, ShapeHandle>();
  for (const face of k.getSubShapes(solid, "face")) handles.set(k.hashCode(face, HASH), face);
  // The faces each edge lies between, by hash code: a flat list of an edge's hash, how many faces, and their hashes.
  const map = k.edgeToFaceMap(solid, HASH);
  const order = new Map<number, number>();
  groups.forEach((group, g) => order.set(group.hash, firstFace + g));
  const meets = new Map<number, Set<number>>();
  for (let i = 0; i < map.length; ) {
    const n = map[i + 1];
    const on = map.slice(i + 2, i + 2 + n).map((hash) => order.get(hash)).filter((face): face is number => face !== undefined);
    for (const a of on) for (const b of on) if (a !== b) (meets.get(a) ?? meets.set(a, new Set()).get(a)!).add(b);
    i += 2 + n;
  }
  return groups.map(({ start, count, hash }, g) => {
    const near = [...(meets.get(firstFace + g) ?? [])].sort((a, b) => a - b);
    const face = handles.get(hash);
    if (face === undefined) return { kind: "other", first: firstTriangle + start, count, reversed: false, area: 0, meets: near };
    const kind = k.surfaceType(face);
    const surface = KINDS.includes(kind as FaceKind) ? surfaceOf(k.surfaceData(face), 0) : { kind: "other" as const };
    if (surface.kind === "cylinder" || surface.kind === "cone" || surface.kind === "torus") {
      // How far round its axis the face goes: its first parameter, the angle round the axis for these surfaces.
      const uv = k.uvBounds(face);
      surface.sweep = uv.uMax - uv.uMin;
    }
    const reversed = looksAgainst(surface, mesh, start, count, k.shapeOrientation(face) === "reversed");
    return { ...surface, first: firstTriangle + start, count, reversed, area: k.getSurfaceArea(face), meets: near };
  });
}

/**
 * What a face of no plain kind counts for in how far the reading is, a flat or a round one counting for 1: free-form faces take
 * nearly all the time of a part that has them, and counted alike the bar would stand near its end for most of the reading.
 */
export const FREE_FORM = 50;

/**
 * Reads a STEP file's bytes into a part: its triangles in the file's own axes, body by body for a file with several, how large it
 * is, how many faces of each kind it has, and its faces. Fails for a file the reader cannot read, or that has no body with a
 * surface. Leaves the reader's shapes to whoever gave it the reader, to let go of.
 *
 * `onProgress` is told, face by face, how much of the meshing is done, a free-form face counted as `FREE_FORM` others. Each face is then meshed by itself before its
 * body is: the body's meshing takes the faces' triangles as they are, so the part is the same, and nearly all the time is spent
 * where it can be told.
 */
export function readStep(k: OcctKernel, bytes: ArrayBuffer, options: ReadOptions, onProgress?: (done: number, total: number) => void): ReadPart {
  const shape = k.importStep(bytes);
  const bodies = k.subShapeCount(shape, "solid");
  const kinds: Record<string, number> = {};
  for (const face of k.getSubShapes(shape, "face")) {
    const kind = k.surfaceType(face);
    kinds[kind] = (kinds[kind] ?? 0) + 1;
  }
  // A file with several bodies is read body by body, so that one of them can be placed by itself. What of such a file is in no
  // body is then left out.
  const solids = bodies > 1 ? k.getSubShapes(shape, "solid") : [shape];
  const fineness = { linearDeflection: options.deflection, angularDeflection: options.angle };
  const toMesh = onProgress ? solids.map((solid) => k.getSubShapes(solid, "face")) : [];
  const weight = (face: ShapeHandle) => (KINDS.includes(k.surfaceType(face) as FaceKind) ? 1 : FREE_FORM);
  const total = toMesh.flat().reduce((sum, face) => sum + weight(face), 0);
  let done = 0;
  // A body the reader makes no triangle of is none that can be placed: it is left out, and not counted.
  const meshed = solids
    .map((solid, i) => {
      for (const face of toMesh[i] ?? []) {
        try {
          k.meshShape(face, fineness);
        } catch {
          // Passed over: the call for the body decides what comes of the face.
        }
        onProgress!((done += weight(face)), total);
      }
      return { solid, mesh: k.meshShape(solid, fineness) };
    })
    .filter(({ mesh }) => mesh.indices.length >= 3);
  // Nine numbers a triangle, and the box round them all.
  const triangles = new Float32Array(meshed.reduce((sum, { mesh }) => sum + mesh.indices.length, 0) * 3);
  const starts: number[] = [];
  const faces: PartFace[] = [];
  const low = [Infinity, Infinity, Infinity];
  const high = [-Infinity, -Infinity, -Infinity];
  let at = 0;
  // Faces that one body's mesh does not give as they are taken are left out for all of the part, which is said: its holes are
  // then told from its triangles alone.
  let facesFit = true;
  for (const { solid, mesh } of meshed) {
    starts.push(at / 9);
    const mine = facesFit ? facesOfBody(k, solid, mesh, at / 9, faces.length) : null;
    if (mine) faces.push(...mine);
    else facesFit = false;
    for (let i = 0; i < mesh.indices.length; i++) {
      const p = mesh.indices[i] * 3;
      for (let axis = 0; axis < 3; axis++) {
        const value = mesh.positions[p + axis];
        triangles[at++] = value;
        if (value < low[axis]) low[axis] = value;
        if (value > high[axis]) high[axis] = value;
      }
    }
  }
  if (triangles.length === 0) throw new Error("the file has no body with a surface in it");
  return {
    triangles,
    size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
    bodies: bodies > 1 ? starts.length : bodies,
    kinds,
    ...(starts.length > 1 ? { starts } : {}),
    ...(facesFit ? { faces } : { facesSetAside: true }),
  };
}
