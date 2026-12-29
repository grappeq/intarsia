// What a face of a part in the 3D view stands for, to be picked by a click on
// it: a level of the part, a hole or an edge, the part whole by its outer
// wall, or nothing, with why. Worked out once for a part as it lies, from its
// triangles as the view shows them and the shapes the drawing has of it, by
// heights and by where each face lies in plan: never by a face's number. Free
// of the window, the view and the core, so that it can be tested.

import type { DesignRegion, FlatArea, Ring } from "../core/types";
import { bodyRange } from "./bodies";
import { isPlainEdge, isSlope, shapeLabel } from "./features";
import { alongOf, distanceToStretch, stretchLength } from "./stretch";
import { isLevelPicked, isWhole, keysOf, levelLabel, pointedWhole, sameTargets, targetShapes, type Picked, type Target } from "./levels";
import type { PartFace, ReadPart } from "./reader";

/** What a face is picked as: a target, or why it is none, in a short sentence. */
export type Aim = { target: Target } | { reason: string };

/** Why a face is no target. */
export const REASONS = {
  unreachable: "The tool cannot reach this face from above.",
  underside: "This is the part's underside: the tool cannot reach it from above.",
  nothingAbove: "Nothing above this face to clear: it is at the stock's surface.",
  noLevel: "This flat face is on no level of the part.",
  unnamed: "The part's levels are not named yet: they can be picked once its file is read.",
  wall: "This wall stands on no level of the part.",
  slope: "This sloped face is on no slope of the part.",
  notCut: "The open step does not cut this.",
} as const;

/** How far apart two heights may be to be one, mm. */
const LEVEL = 0.02;
/** How far a point may lie outside a shape in plan and still be on it, mm: a wall's triangles lie on the shape's edge. */
const BESIDE = 0.1;
/** Of a face's area, the share that looks down for the tool not to reach it. */
const DOWN = 0.3;

type P3 = [number, number, number];

/** A part as the view shows it, with what it takes to tell what each of its faces is. */
export interface PartPick {
  /** Its triangles, nine numbers each, for the part at the stock's corner on its bottom: the view's own, in the same order. */
  mesh: Float32Array;
  /** Where the mesh's origin lies in the stock, mm: the part's corner and its lift. */
  at: readonly [number, number, number];
  /** Its faces, as runs of the mesh's triangles; missing where the reader gave none: each triangle is then a face of its own. */
  faces?: readonly PartFace[];
  /**
   * The same triangles in the axes of the file, for the faces' own surfaces to say which way they look out, where their winding
   * says otherwise. The mesh is the file's triangles stood, turned and moved, which changes no winding.
   */
  file?: Float32Array;
  /** The part's shapes in the drawing. */
  regions: readonly DesignRegion[];
  /** The stock's thickness, mm. */
  thickness: number;
}

/** What each triangle of a part's mesh is picked as: by triangle, which of `aims`. */
export interface FaceTable {
  of: Uint32Array;
  aims: Aim[];
  /**
   * By triangle, which of `aims` lies under the edge it is picked as, -1 for none: the face's own shape, the outline by its wall or
   * the level, as it would be without the edge. What it is picked as while the open step cannot cut the edge. Missing for none.
   */
  under?: Int32Array;
  /** By triangle, for a face picked as an edge that a slope lies over: the level or wall under it with no slope, for a step that holds neither the edge nor the slope. -1 for none. */
  flat?: Int32Array;
  /**
   * By triangle, which of `aims` is the plain edge it stands for, -1 for none: an upright wall whose top is a plain edge's line and
   * lies on its ring (a hole's, a pocket's or the outer wall, an island's), or a level face looking up at the height of some plain
   * edge, wherever its corners are (for it is the click that tells how near the ring it is, `rimPicked`). A plain edge has no faces
   * of its own: what is picked as it while a step that cuts it is open. Missing for none.
   */
  rim?: Int32Array;
  /**
   * By triangle, 1 where `rim` is of a level face: such a face is picked as a plain edge only by a click on it near the ring
   * (`rimPicked`), for a face can run far from any ring. Missing for none.
   */
  rimFlat?: Uint8Array;
  /** Of the plain edges, the one whose line lies at height `z` nearest (x, y) in plan, within `reach`: its place in `aims`, or -1. */
  rimNear?: (x: number, y: number, z: number, reach: number) => number;
}

/** How far a wall may lie from a plain edge's ring in plan and be the wall under it, mm: a coarse mesh's walls are chords of the ring. */
const RIM_WALL = 0.5;
/**
 * The least that a click on a level face at a plain edge's height may be from its ring, in plan, to pick it, mm: a click farther
 * off is what the face is without the edge. The reach is more where the screen asks for it (`rimReach`).
 */
export const RIM_CLICK = 1.5;
/** How far from a plain edge's ring a click on a level face may be on the screen, in CSS pixels, to pick it. */
export const RIM_PIXELS = 8;
/** The most that a click on a level face may be from a plain edge's ring, in plan, to pick it, mm, however far the view is out. */
export const RIM_MOST = 6;

/**
 * How far from a plain edge's ring a click on a level face may be, in plan, to pick it, mm: `RIM_PIXELS` of the screen, where one
 * pixel covers `mmPerPixel` of the model across the view, and more where the face is seen at a slant, `facing` being how squarely
 * (the cosine of the angle between the view ray and the face's normal, 1 face on): not under a quarter of it, so that a face seen
 * edge on does not reach for ever. The slant is taken for every direction, so across it the reach is more pixels than that, not
 * fewer. Never under `RIM_CLICK`, never over `RIM_MOST`; a number that is not positive and finite is no
 * measure, and gives `RIM_CLICK`.
 */
export function rimReach(mmPerPixel: number, facing: number): number {
  if (!(mmPerPixel > 0) || !Number.isFinite(mmPerPixel) || !Number.isFinite(facing)) return RIM_CLICK;
  return clampReach((RIM_PIXELS * mmPerPixel) / Math.max(Math.abs(facing), 0.25));
}

/**
 * The reach (`rimReach`) at a point of a perspective view: `depth` mm from the camera along its axis, `fov` degrees of view over
 * `heightPx` CSS pixels, the view ray's Z `rayZ` (a level face's normal is Z, so it is the facing).
 */
export function rimReachAt(depth: number, fov: number, heightPx: number, rayZ: number): number {
  return rimReach((2 * depth * Math.tan((fov * Math.PI) / 360)) / heightPx, rayZ);
}

/** A reach held between `RIM_CLICK` and `RIM_MOST`; not a number, `RIM_CLICK`. */
function clampReach(reach: number): number {
  return Number.isFinite(reach) ? Math.min(RIM_MOST, Math.max(RIM_CLICK, reach)) : RIM_CLICK;
}
/** The side of a cell of the grid the rings of plain edges are kept in, mm. */
const RIM_CELL = 2;

/** A grid of the plain edges' rings, by segment, for the one near a point: only the segments near it are measured. */
export interface RimGrid {
  /** The plain edge whose line lies at height `z` nearest (x, y) in plan, within `reach` (at most the grid's `most`), or undefined. */
  near(x: number, y: number, z: number, reach: number): DesignRegion | undefined;
  /** How many segments were measured, all told: what a test counts the work by. */
  measured: number;
}

/**
 * The rings of `plains` in a grid, each segment in every cell within `most` of it, so that a point's own cell holds every segment
 * within `most` of the point. A long segment is walked along, not boxed: a slanting one fills no square of cells.
 */
export function rimGrid(plains: readonly DesignRegion[], most: number): RimGrid {
  const cells = new Map<number, number[]>();
  const segments: number[] = [];
  const owner: number[] = [];
  const cellKey = (ix: number, iy: number) => (ix + 1048576) * 2097152 + (iy + 1048576);
  const step = RIM_CELL / 2;
  // A point within `most` of a segment lies within this of one of the samples along it, a step apart.
  const half = most + step / 2;
  plains.forEach((region, r) => {
    for (const ring of [region.outer, ...(region.holes ?? [])]) {
      for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
        const [ax, ay] = ring[j];
        const [bx, by] = ring[i];
        const s = owner.push(r) - 1;
        segments.push(ax, ay, bx, by);
        const samples = Math.max(1, Math.ceil(Math.hypot(bx - ax, by - ay) / step));
        for (let k = 0; k <= samples; k++) {
          const [px, py] = [ax + ((bx - ax) * k) / samples, ay + ((by - ay) * k) / samples];
          for (let ix = Math.floor((px - half) / RIM_CELL); ix <= Math.floor((px + half) / RIM_CELL); ix++)
            for (let iy = Math.floor((py - half) / RIM_CELL); iy <= Math.floor((py + half) / RIM_CELL); iy++) {
              const key = cellKey(ix, iy);
              let list = cells.get(key);
              if (!list) cells.set(key, (list = []));
              if (list[list.length - 1] !== s) list.push(s);
            }
        }
      }
    }
  });
  const grid: RimGrid = {
    measured: 0,
    near(x, y, z, reach) {
      const list = cells.get(cellKey(Math.floor(x / RIM_CELL), Math.floor(y / RIM_CELL)));
      if (!list) return undefined;
      const within = Math.min(reach, most);
      let [best, off] = [-1, Infinity];
      for (const s of list) {
        if (Math.abs(plains[owner[s]].feature!.floor - z) > LEVEL) continue;
        grid.measured++;
        const o = s * 4;
        const [ax, ay, dx, dy] = [segments[o], segments[o + 1], segments[o + 2] - segments[o], segments[o + 3] - segments[o + 1]];
        const length = dx * dx + dy * dy;
        const t = length === 0 ? 0 : Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / length));
        const d = Math.hypot(x - ax - t * dx, y - ay - t * dy);
        if (d <= within && d < off) [best, off] = [owner[s], d];
      }
      return best < 0 ? undefined : plains[best];
    },
  };
  return grid;
}

/**
 * The faces of a part that a mesh of it has: those of the body placed, their runs counted from the body's first triangle, as the
 * core's mesh of a body is of its triangles alone, in their order; and the body's triangles in the file's axes. No faces where the
 * reader gave none, or set them aside.
 */
export function facesOfMesh(part: Pick<ReadPart, "triangles" | "starts" | "faces">, body: number | undefined): { faces?: PartFace[]; file: Float32Array } {
  const range = bodyRange(part, body) ?? [0, part.triangles.length / 9];
  const file = part.triangles.subarray(range[0] * 9, range[1] * 9);
  if (!part.faces) return { file };
  const faces = part.faces.filter((face) => face.first >= range[0] && face.first + face.count <= range[1]).map((face) => ({ ...face, first: face.first - range[0] }));
  return { faces, file };
}

/**
 * Whether what is at hand of a part's faces is of the triangles shown. It is not where a part that was shown before is shown again,
 * whose triangles are kept while its faces come a moment later, nor while the triangles of its old body or file are still shown. A
 * table made then would take every triangle for a face of its own, which for a part of a million of them holds the page for minutes.
 */
export const facesFit = (faces: ReturnType<typeof facesOfMesh> | undefined, mesh: Float32Array): faces is ReturnType<typeof facesOfMesh> => faces !== undefined && faces.file.length === mesh.length;

/** The face a triangle of the mesh is of, by its place among the faces' runs: the face's place in `faces`, or -1. */
export function faceAt(faces: readonly Pick<PartFace, "first" | "count">[], triangle: number): number {
  let [low, high] = [0, faces.length - 1];
  while (low <= high) {
    const mid = (low + high) >> 1;
    const face = faces[mid];
    if (triangle < face.first) high = mid - 1;
    else if (triangle >= face.first + face.count) low = mid + 1;
    else return mid;
  }
  return -1;
}

const sub = (a: P3, b: P3): P3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a: P3, b: P3): P3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a: P3, b: P3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const corner = (t: Float32Array, i: number, k: number): P3 => [t[i * 9 + k * 3], t[i * 9 + k * 3 + 1], t[i * 9 + k * 3 + 2]];

/** A triangle's normal by its winding, its length twice its area. */
function wound(t: Float32Array, i: number): P3 {
  const a = corner(t, i, 0);
  return cross(sub(corner(t, i, 1), a), sub(corner(t, i, 2), a));
}

/** The way a face's own surface looks out of the part at a point, in the file's axes, or null where its kind says nothing: as the reader tells `reversed`. */
function surfaceOut(face: PartFace, p: P3): P3 | null {
  const sign = face.reversed ? -1 : 1;
  if (face.kind === "plane" && face.normal) return face.normal.map((v) => v * sign) as P3;
  if (!face.at) return null;
  const d = sub(p, face.at);
  if (face.kind === "sphere") return d.map((v) => v * sign) as P3;
  if (!face.axis) return null;
  const along = dot(d, face.axis);
  const radial: P3 = [d[0] - along * face.axis[0], d[1] - along * face.axis[1], d[2] - along * face.axis[2]];
  if (face.kind === "cylinder" || face.kind === "cone") return radial.map((v) => v * sign) as P3;
  return null;
}

/** Whether a face's triangles are wound against the way its surface looks out: their normals are then turned round. */
function woundAgainst(face: PartFace, file: Float32Array): boolean {
  let sum = 0;
  for (let i = face.first; i < face.first + face.count; i++) {
    const n = wound(file, i);
    const c = centroid(file, i);
    const out = surfaceOut(face, c);
    if (out) sum += dot(n, out);
  }
  return sum < 0;
}

function centroid(t: Float32Array, i: number): P3 {
  const o = i * 9;
  return [(t[o] + t[o + 3] + t[o + 6]) / 3, (t[o + 1] + t[o + 4] + t[o + 7]) / 3, (t[o + 2] + t[o + 5] + t[o + 8]) / 3];
}

/** Whether a point lies inside a ring, by the crossings of a line from it. */
function inside(ring: Ring, x: number, y: number): boolean {
  let within = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i];
    const [xj, yj] = ring[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) within = !within;
  }
  return within;
}

/** How far a point lies from a ring's edge, mm. */
function fromRing(ring: Ring, x: number, y: number): number {
  let best = Infinity;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [ax, ay] = ring[j];
    const [bx, by] = ring[i];
    const [dx, dy] = [bx - ax, by - ay];
    const length = dx * dx + dy * dy;
    const t = length === 0 ? 0 : Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / length));
    best = Math.min(best, Math.hypot(x - ax - t * dx, y - ay - t * dy));
  }
  return best;
}

/** How far a point lies outside a shape in plan, its outer ring less its holes, mm: 0 inside it. */
function outside(shape: { outer: Ring; holes?: Ring[] }, x: number, y: number): number {
  const holes = shape.holes ?? [];
  if (inside(shape.outer, x, y) && !holes.some((hole) => inside(hole, x, y))) return 0;
  return Math.min(fromRing(shape.outer, x, y), ...holes.map((hole) => fromRing(hole, x, y)));
}

/**
 * How far from an edge's line its bevel or rounding lies at height `z`, mm, seen from above: none at its foot, its whole width at
 * the top it is shaped from; straight up a bevel, along a quarter round for a rounding.
 */
export function bandAt(edge: { floor: number; top: number; width: number; rounding: boolean }, z: number): number {
  const high = edge.top - edge.floor;
  const t = high <= 0 ? 1 : Math.max(0, Math.min(1, (z - edge.floor) / high));
  return edge.rounding ? edge.width * (1 - Math.sqrt(1 - t * t)) : edge.width * t;
}

/**
 * Which of a part's edges a point of a sloped or rounded face lies on, or none: an edge's own band, near its line (the ring of its
 * shape, where the sharp corner was), on the side its material is cut away (inside the shape for an outside edge, outside it for
 * an inside one), no further from the line than its width and between its heights. Of two that could have it, the one whose
 * surface it lies nearest, by how far from its line the bevel lies at that height; then the nearer line. Not the first shape that
 * holds the point: a bevel round a part's top holds in plan every countersink and pocket rim within it.
 */
export function edgeAt(edges: readonly DesignRegion[], x: number, y: number, z: number, thickness: number): DesignRegion | undefined {
  let best: DesignRegion | undefined;
  let [score, near] = [Infinity, Infinity];
  for (const region of edges) {
    const f = region.feature!;
    const top = f.top ?? Math.max(thickness, f.floor);
    if (z < f.floor - LEVEL || z > top + LEVEL) continue;
    // A bevel along part of its rim has the stretch for its line: a point beside the rest of the rim is not on it.
    const along = alongOf(region.feature);
    const rings = [region.outer, ...(region.holes ?? [])];
    const line = along ? distanceToStretch(region.outer, along, x, y) : Math.min(...rings.map((ring) => fromRing(ring, x, y)));
    if (line === Infinity) continue;
    const within = outside(region, x, y) === 0;
    const side = f.edge?.side;
    if (side === "outside" && !within && line > BESIDE) continue;
    if (side === "inside" && within && line > BESIDE) continue;
    const width = f.edge?.width ?? top - f.floor;
    if (line > width + BESIDE) continue;
    const off = Math.abs(line - bandAt({ floor: f.floor, top, width, rounding: f.edge?.radius !== undefined && f.edge.angle === undefined }, z));
    if (off < score - 1e-9 || (Math.abs(off - score) <= 1e-9 && line < near)) [best, score, near] = [region, off, line];
  }
  return best;
}

/**
 * The slope of a part (`isSlope`) a point of a sloped or curved face lies in, or none: in its region seen from above, within a hair
 * of it, and between its floor and its top. The core finds a slope from the triangles of its faces that are seen from above, its
 * floor and top their lowest and highest corners, so a face under an overhang, lower than the slope over it, is not of it.
 */
export function slopeAt(slopes: readonly DesignRegion[], x: number, y: number, z: number): DesignRegion | undefined {
  return slopes.find((region) => {
    const f = region.feature!;
    const top = f.top ?? f.floor;
    return z >= f.floor - LEVEL && z <= top + LEVEL && outside(region, x, y) <= BESIDE;
  });
}

/**
 * Which piece each triangle of a run is of, by its place in the run: triangles that share an edge (two corners, as the mesh gives
 * them, to a thousandth of a mm) are one piece. Numbered from 0.
 */
export function pieces(mesh: Float32Array, first: number, count: number): number[] {
  const parent = Array.from({ length: count }, (_, i) => i);
  const find = (i: number): number => (parent[i] === i ? i : (parent[i] = find(parent[i])));
  const key = (i: number, k: number) => `${Math.round(mesh[(first + i) * 9 + k * 3] * 1000)},${Math.round(mesh[(first + i) * 9 + k * 3 + 1] * 1000)},${Math.round(mesh[(first + i) * 9 + k * 3 + 2] * 1000)}`;
  const seen = new Map<string, number>();
  for (let i = 0; i < count; i++) {
    for (let k = 0; k < 3; k++) {
      const [a, b] = [key(i, k), key(i, (k + 1) % 3)];
      const edge = a < b ? `${a}|${b}` : `${b}|${a}`;
      const other = seen.get(edge);
      if (other === undefined) seen.set(edge, i);
      else parent[find(i)] = find(other);
    }
  }
  const number = new Map<number, number>();
  return parent.map((_, i) => {
    const root = find(i);
    if (!number.has(root)) number.set(root, number.size);
    return number.get(root)!;
  });
}

/** A face as the table works with it: its run of the mesh's triangles, and which way they look out, by its surface where known. */
interface Run {
  first: number;
  count: number;
  plane: boolean;
  flip: boolean;
}

/**
 * What each triangle of a part is picked as, worked out once for the part as it lies and the shapes it has:
 * - a flat face looking up, on a level's floor: that level, decided triangle by triangle, so that one face that two levels share
 *   is each where it lies; on the floor of a hole or another shape of its own, that shape; at the stock's surface, nothing;
 * - a face that looks down, or mostly so, as the part's underside or an undercut: nothing;
 * - a bevel or rounding on an edge's own band: that edge (`edgeAt`);
 * - a sloped or curved face seen from above that lies in a slope of the part, in plan and between its floor and its top: that slope
 *   (`slopeAt`), so that any face of it lights the whole slope;
 * - a wall or bottom of a hole, or of a way through, or any face within another shape of its own between its heights: that shape;
 * - the part's outer wall: the outline, the part whole;
 * - an inner wall, or a slope or fillet rising from a level's floor: the level at its foot;
 * - any other: nothing, with why.
 * Beside that, `rim`: the plain edge an upright wall stands under, or a level face lies at the height of (`FaceTable.rim`).
 */
export function faceTable(part: PartPick): FaceTable {
  const count = part.mesh.length / 9;
  const aims: Aim[] = [];
  const named = new Map<string, number>();
  const aimOf = (aim: Aim): number => {
    const name = "reason" in aim ? `!${aim.reason}` : `${aim.target.shape}:${aim.target.key ?? ""}`;
    let n = named.get(name);
    if (n === undefined) named.set(name, (n = aims.push(aim) - 1));
    return n;
  };
  const of = new Uint32Array(count);
  const under = new Int32Array(count).fill(-1);
  const flat = new Int32Array(count).fill(-1);
  const rim = new Int32Array(count).fill(-1);
  const outline = part.regions.find((region) => region.feature?.kind === "outline" && !region.feature.lost);
  const others = part.regions.filter((region) => region !== outline && !region.feature?.lost && region.feature?.kind !== "outline");
  // A plain edge has no band of its own: it is no face's edge, and only stands over the walls and floors at its ring.
  const plains = others.filter((region) => isPlainEdge(region.feature));
  const edges = others.filter((region) => region.feature?.kind === "edge" && !isPlainEdge(region.feature));
  const grid = plains.length > 0 ? rimGrid(plains, Math.max(RIM_WALL, RIM_MOST)) : undefined;
  const rimFlat = new Uint8Array(count);
  const heights = plains.map((region) => ({ id: region.id, floor: region.feature!.floor }));
  const shapes = others.filter((region) => region.feature?.kind === "area" || region.feature?.kind === "hole");
  const slopes = others.filter((region) => isSlope(region.feature));
  const areas: FlatArea[] = outline?.feature?.areas ?? [];
  const named9 = keysOf(outline).length > 0;
  const bottom = outline?.feature?.floor ?? part.at[2];
  const [dx, dy, dz] = part.at;
  const runs: Run[] = part.faces?.length
    ? part.faces.map((face) => ({ first: face.first, count: face.count, plane: face.kind === "plane", flip: part.file ? woundAgainst(face, part.file) : false }))
    : Array.from({ length: count }, (_, i) => ({ first: i, count: 1, plane: false, flip: false }));

  /** The level, or the part whole, or why not, of what lies at height `z` at (x, y) on an area's floor, within `beside` of it. */
  const levelAt = (x: number, y: number, z: number, beside: number): Aim | null => {
    let best: FlatArea | null = null;
    let near = Infinity;
    for (const area of areas) {
      if (Math.abs(area.floor - z) > LEVEL) continue;
      const off = outside(area, x, y);
      if (off <= beside && off < near) [best, near] = [area, off];
    }
    if (!best || !outline) return null;
    if (best.floor >= part.thickness - LEVEL) return { reason: REASONS.nothingAbove };
    if (areas.length === 1) return { target: { shape: outline.id } };
    if (!named9 || !best.key) return { reason: REASONS.unnamed };
    return { target: { shape: outline.id, key: best.key } };
  };
  /** The shape of its own, other than an edge, that a point lies on, between its heights. */
  const shapeAt = (list: readonly DesignRegion[], x: number, y: number, z: number): DesignRegion | undefined =>
    list.find((region) => {
      const f = region.feature!;
      const top = f.top ?? Math.max(part.thickness, f.floor);
      const low = f.hole?.end === "point" && f.hole.tip !== undefined ? Math.min(f.floor, f.hole.tip) : f.floor;
      return z >= low - LEVEL && z <= top + LEVEL && outside(region, x, y) <= BESIDE;
    });

  // By run: its lowest height, and whether it rises from below and is yet on no level, for the faces it meets to say.
  const lows: number[] = [];
  const rising: boolean[] = [];
  for (const run of runs) {
    // The run's triangles in the stock, which way each looks out, and how much of it looks which way.
    let [total, down, up, upright] = [0, 0, 0, 0];
    let [zLow, zHigh] = [Infinity, -Infinity];
    let [xLow, xHigh, yLow, yHigh] = [Infinity, -Infinity, Infinity, -Infinity];
    for (let i = run.first; i < run.first + run.count; i++) {
      const n = wound(part.mesh, i);
      const length = Math.hypot(...n);
      const area = length / 2;
      const nz = length === 0 ? 0 : ((run.flip ? -1 : 1) * n[2]) / length;
      total += area;
      if (nz < -0.1) down += area;
      if (nz > 0.98) up += area;
      if (Math.abs(nz) < 0.05) upright += area;
      for (let k = 0; k < 3; k++) {
        const [x, y, z] = corner(part.mesh, i, k);
        zLow = Math.min(zLow, z + dz);
        zHigh = Math.max(zHigh, z + dz);
        [xLow, xHigh, yLow, yHigh] = [Math.min(xLow, x + dx), Math.max(xHigh, x + dx), Math.min(yLow, y + dy), Math.max(yHigh, y + dy)];
      }
    }
    const fill = (aim: Aim) => of.fill(aimOf(aim), run.first, run.first + run.count);
    lows.push(zLow);
    rising.push(false);
    if (total === 0) {
      fill({ reason: REASONS.slope });
      continue;
    }
    if (down / total > DOWN) {
      fill({ reason: zHigh <= bottom + LEVEL ? REASONS.underside : REASONS.unreachable });
      continue;
    }
    // A flat face looking up: each triangle where it lies, for a face may lie on two levels. But a triangle is judged by its centroid,
    // and the long thin triangles of a face with holes have theirs off the shape the drawing has (the mesh's hole is coarser than the
    // drawing's ring): one such triangle would be a face of its own, seen as a streak. So the triangles that touch along an edge are
    // one piece, and a piece is what most of its area is.
    // A face that looks up but rises, as a gentle ramp, is judged as a slope is where the part has slopes: it may lie in one.
    const level = slopes.length === 0 || zHigh - zLow <= 2 * LEVEL;
    if (up / total > 0.9 && level && (run.plane || run.count === 1 || !part.faces?.length)) {
      const alone: number[] = [];
      for (let i = run.first; i < run.first + run.count; i++) {
        const [x, y, z] = centroid(part.mesh, i);
        const [px, py, pz] = [x + dx, y + dy, z + dz];
        const own = shapes.find((region) => Math.abs(region.feature!.floor - pz) <= LEVEL && outside(region, px, py) <= BESIDE);
        const aim: Aim = own ? { target: { shape: own.id } } : (levelAt(px, py, pz, BESIDE) ?? { reason: pz >= part.thickness - LEVEL ? REASONS.nothingAbove : REASONS.noLevel });
        alone.push(aimOf(aim));
        // A level triangle at some plain edge's height may be clicked at that rim, whatever the triangulation: the click itself tells
        // whether it is near enough, and to which (`rimPicked`), by the reach the screen gives.
        if (heights.length > 0 && heights.some((h) => Math.abs(h.floor - pz) <= LEVEL)) {
          rim[i] = aimOf({ target: { shape: heights.find((h) => Math.abs(h.floor - pz) <= LEVEL)!.id } });
          rimFlat[i] = 1;
        }
      }
      const piece = pieces(part.mesh, run.first, run.count);
      // A triangle that found a level keeps it, as a face over two adjacent levels has each where it lies. One that found none is
      // what most of its piece is, by the levels the piece's other triangles found, or by the reasons where they found none.
      const weights = new Map<number, [Map<number, number>, Map<number, number>]>();
      alone.forEach((n, k) => {
        const found = "target" in aims[n];
        const both = weights.get(piece[k]) ?? [new Map<number, number>(), new Map<number, number>()];
        const votes = both[found ? 0 : 1];
        votes.set(n, (votes.get(n) ?? 0) + Math.hypot(...wound(part.mesh, run.first + k)));
        weights.set(piece[k], both);
      });
      const chosen = new Map<number, number>();
      for (const [which, both] of weights) {
        const votes = both[0].size > 0 ? both[0] : both[1];
        let [best, most] = [0, -1];
        for (const [n, weight] of votes) if (weight > most) [best, most] = [n, weight];
        chosen.set(which, best);
      }
      alone.forEach((n, k) => (of[run.first + k] = "target" in aims[n] ? n : chosen.get(piece[k])!));
      continue;
    }
    // Any other face, by the most of its area: a few of its triangles, spread along it, say where it lies.
    const wall = upright / total > 0.9;
    const reach = wall ? BESIDE : BESIDE + Math.min(xHigh - xLow, yHigh - yLow);
    // Each sample votes twice: for what it is, an edge first, and for what lies under the edge, as it would be without it.
    const votes = new Map<number, number>();
    const below = new Map<number, number>();
    const overEdge = new Map<number, number>();
    // An upright wall whose top is a plain edge's line, on its ring: by the samples, the edge most of it lies under.
    const rims = new Map<number, number>();
    let sampled = 0;
    const step = Math.max(1, Math.floor(run.count / 32));
    for (let i = run.first; i < run.first + run.count; i += step) {
      const [x, y, z] = centroid(part.mesh, i);
      const [px, py, pz] = [x + dx, y + dy, z + dz];
      if (wall && grid) {
        const weight = Math.hypot(...wound(part.mesh, i));
        sampled += weight;
        const found = grid.near(px, py, zHigh, RIM_WALL);
        if (found) rims.set(found.id, (rims.get(found.id) ?? 0) + weight);
      }
      const edge = wall ? undefined : edgeAt(edges, px, py, pz, part.thickness);
      const own = shapeAt(shapes, px, py, pz);
      // A hole's or an area's own faces are none of a slope's: the core leaves a hole's faces out of its slopes.
      const slope = wall || own ? undefined : slopeAt(slopes, px, py, pz);
      let aim: Aim | null = own ? { target: { shape: own.id } } : null;
      // On the outline's outer edge: the part's outer wall.
      if (!aim && outline && fromRing(outline.outer, px, py) <= BESIDE) aim = { target: { shape: outline.id } };
      aim ??= levelAt(px, py, zLow, reach);
      aim ??= { reason: wall ? REASONS.wall : REASONS.slope };
      const weight = Math.hypot(...wound(part.mesh, i));
      const n = edge ? aimOf({ target: { shape: edge.id } }) : slope ? aimOf({ target: { shape: slope.id } }) : aimOf(aim);
      votes.set(n, (votes.get(n) ?? 0) + weight);
      const m = aimOf(aim);
      below.set(m, (below.get(m) ?? 0) + weight);
      // Under an edge the slope that covers it, where there is one, for a step that cannot cut the edge but holds the slope.
      const s = slope ? aimOf({ target: { shape: slope.id } }) : m;
      overEdge.set(s, (overEdge.get(s) ?? 0) + weight);
    }
    const most = (of: Map<number, number>) => {
      let [chosen, heaviest] = [0, -1];
      for (const [n, weight] of of) if (weight > heaviest) [chosen, heaviest] = [n, weight];
      return chosen;
    };
    const chosen = most(votes);
    of.fill(chosen, run.first, run.first + run.count);
    const picked = aims[chosen];
    // An edge or a slope: what lies under it, for a step open that cannot cut it. Under a slope it is made what the face is without
    // the part's slopes, once all faces are known (below).
    if ("target" in picked && [...edges, ...slopes].some((one) => one.id === picked.target.shape)) {
      const isEdge = edges.some((one) => one.id === picked.target.shape);
      under.fill(most(isEdge ? overEdge : below), run.first, run.first + run.count);
      if (isEdge) flat.fill(most(below), run.first, run.first + run.count);
    }
    // More than half of the wall under one plain edge's line is that edge's wall.
    let [rimmed, rimWeight] = [-1, 0];
    for (const [id, weight] of rims) if (weight > rimWeight) [rimmed, rimWeight] = [id, weight];
    if (rimmed >= 0 && rimWeight > sampled / 2) rim.fill(aimOf({ target: { shape: rimmed } }), run.first, run.first + run.count);
    const said = aims[chosen];
    rising[rising.length - 1] = "reason" in said && (said.reason === REASONS.wall || said.reason === REASONS.slope);
  }
  // A wall or a slope on no level that meets one at or below its foot, as a wall over a fillet at a floor's edge, is of the highest
  // such level: what it stands on. Through a few faces, each taking it from the one below it.
  const floorOf = new Map(areas.map((area) => [area.key, area.floor]));
  for (let pass = 0; pass < 3 && part.faces?.length; pass++) {
    let changed = false;
    runs.forEach((run, r) => {
      if (!rising[r]) return;
      let best: { n: number; floor: number } | null = null;
      for (const other of part.faces![r].meets ?? []) {
        const aim = aims[of[runs[other]?.first ?? -1] ?? -1];
        if (!aim || !("target" in aim) || aim.target.key === undefined) continue;
        const floor = floorOf.get(aim.target.key);
        if (floor !== undefined && floor <= lows[r] + LEVEL && (!best || floor > best.floor)) best = { n: of[runs[other].first], floor };
      }
      if (!best) return;
      of.fill(best.n, run.first, run.first + run.count);
      rising[r] = false;
      changed = true;
    });
    if (!changed) break;
  }
  // Under a face picked as a slope: what it is with the part's slopes left out, as it was before slopes were found, so that a step that
  // cannot take the slope, or a pocket on its flat levels, takes what it took there: a fillet's face the level at its foot.
  if (slopes.length > 0) {
    const ids = new Set(slopes.map((one) => one.id));
    const plain = faceTable({ ...part, regions: part.regions.filter((region) => !isSlope(region.feature)) });
    for (let i = 0; i < count; i++) {
      const aim = aims[of[i]];
      if ("target" in aim && ids.has(aim.target.shape)) under[i] = aimOf(plain.aims[plain.of[i]]);
    }
  }
  if (!grid) return { of, aims, under, flat };
  const rimNear = (x: number, y: number, z: number, reach: number): number => {
    const region = grid.near(x, y, z, reach);
    return region ? aimOf({ target: { shape: region.id } }) : -1;
  };
  return { of, aims, under, flat, rim, rimFlat, rimNear };
}

/**
 * Which of `aims` a click on a triangle at `at` (in the stock, mm) is picked as for a plain edge, or -1: of a wall, the edge it stands
 * under, wherever on it the click is; of a level face, the plain edge at the click's height whose ring is within `reach` of the
 * click in plan (`RIM_CLICK` where not given, held between `RIM_CLICK` and `RIM_MOST`), the nearer of two, and none where the click
 * is farther, or not given.
 */
export function rimPicked(table: FaceTable, triangle: number, at?: readonly [number, number, number], reach = RIM_CLICK): number {
  const rim = table.rim?.[triangle] ?? -1;
  if (rim < 0 || !table.rimFlat?.[triangle]) return rim;
  if (!at || !table.rimNear) return -1;
  return table.rimNear(at[0], at[1], at[2], clampReach(reach));
}

/** What a triangle of the mesh is picked as, or null for one the table has not. */
export function aimAt(table: FaceTable, triangle: number): Aim | null {
  return triangle >= 0 && triangle < table.of.length ? table.aims[table.of[triangle]] : null;
}

/** The same target: the same shape or level, and the same shapes pointed at beside it (`sameTargets`). */
export const sameTarget = (a: Target | null | undefined, b: Target | null | undefined): boolean => sameTargets(a, b);

/**
 * Whether what a face is picked as is lit as pointed at: the very target pointed at, or a shape, or a level of it, among the shapes
 * pointed at whole, one or several at once (as at the button that adds the shapes alike to a picked one).
 */
export const aimPointed = (target: Target, hovered: Target | null | undefined): boolean => sameTargets(target, hovered) || pointedWhole(hovered, target.shape);

/** The triangles that stand for a target, to be lit: of every face picked as it, and of the shapes it points at beside it, whole. */
export function trianglesOf(table: FaceTable, target: Target): number[] {
  const whole = targetShapes(target);
  const wanted = new Set(table.aims.flatMap((aim, n) => ("target" in aim && (sameTarget(aim.target, target) || (aim.target.key === undefined && whole.includes(aim.target.shape))) ? [n] : [])));
  const out: number[] = [];
  table.of.forEach((n, i) => wanted.has(n) && out.push(i));
  return out;
}

/**
 * The aim as it is offered: a level where levels can be picked, with no step open or a Pocket; otherwise a level stands for the part
 * whole, as a click inside the part does in the drawing then.
 */
export function offered(aim: Aim, levels: boolean): Aim {
  return "target" in aim && aim.target.key !== undefined && !levels ? { target: { shape: aim.target.shape } } : aim;
}

/**
 * What a face is picked as while a step is open, from what the table says of it (`aim`, and `under` the edge, -1 for none): as it is
 * offered (`offered`); and where the open step cannot cut its shape and does not hold it, `yields` (`givesWay`, the drawing's rule),
 * what lies under it if that is one the step can cut, else nothing, with why. A shape the step holds never gives way, so that it can
 * be taken out. Before all of it, the plain edge the face stands for (`rim`, -1 for none; `FaceTable.rim`), where it does not give
 * way: a plain edge gives way unless a chamfer is open (`givesWay`, `shapeHidden`), and then it is what a click on its wall takes.
 */
export function aimPassed(table: FaceTable, aim: number, under: number, levels: boolean, yields: (shape: number) => boolean, rim = -1, flat = -1): Aim {
  const edge = rim >= 0 ? table.aims[rim] : undefined;
  if (edge && "target" in edge && !yields(edge.target.shape)) return edge;
  const first = offered(table.aims[aim], levels);
  if (!("target" in first) || !yields(first.target.shape)) return first;
  const next = under >= 0 ? offered(table.aims[under], levels) : null;
  if (next && "target" in next && !yields(next.target.shape)) return next;
  // Under an edge a slope covers: the slope the step cannot take gives way to the level under the edge, as the edge did before slopes.
  const level = flat >= 0 && flat !== under ? offered(table.aims[flat], levels) : null;
  if (level && "target" in level && !yields(level.target.shape)) return level;
  return { reason: REASONS.notCut };
}

/**
 * What a triangle of the mesh is picked as while a step is open (`aimPassed`), or null for one the table has not. `at`: where on it
 * the pointer is, in the stock, mm, which tells whether a click on a level face is at a plain edge's rim, within `reach` of it
 * (`rimPicked`).
 */
export function aimOffered(table: FaceTable, triangle: number, levels: boolean, yields: (shape: number) => boolean = () => false, at?: readonly [number, number, number], reach?: number): Aim | null {
  if (triangle < 0 || triangle >= table.of.length) return null;
  return aimPassed(table, table.of[triangle], table.under?.[triangle] ?? -1, levels, yields, rimPicked(table, triangle, at, reach), table.flat?.[triangle] ?? -1);
}

/** Whether a target is picked: a level picked, or with its part whole; the part whole by its outline; another shape picked. */
export function targetPicked(target: Target, picked: Picked, outline: number | undefined): boolean {
  if (target.key !== undefined) return isLevelPicked(picked, { shape: target.shape, key: target.key });
  return target.shape === outline ? isWhole(picked, target.shape) : picked.ids.includes(target.shape);
}

/**
 * Whether a target is lit in 3D as what the open step cuts: picked (`targetPicked`), or a shape the step clears all the same though it
 * does not hold it (`cleared`: a slope of a part a pocket down to the part holds whole, `clearedWhole`).
 */
export function targetCut(target: Target, picked: Picked, outline: number | undefined, cleared: (shape: number) => boolean = () => false): boolean {
  return targetPicked(target, picked, outline) || (target.key === undefined && cleared(target.shape));
}

/** What is said of an aim where the pointer is: a target as the drawing names it, or the reason it is none. */
export function aimWords(aim: Aim, regions: readonly DesignRegion[], partName: string | undefined, thickness: number, picked: boolean): string {
  if ("reason" in aim) return aim.reason;
  const region = regions.find((one) => one.id === aim.target.shape);
  if (!region) return `Shape ${aim.target.shape}`;
  if (aim.target.key !== undefined) {
    const area = region.feature?.areas?.find((one) => one.key === aim.target.key);
    if (area) return levelLabel({ area, shape: region.id, partName, thickness, picked });
  }
  const label = shapeLabel({ id: region.id, open: false, feature: region.feature, partName, locked: false, selected: picked, thickness, alongLength: stretchLength(region) });
  return region.feature?.kind === "outline" ? `The whole part: ${label}` : label;
}

/** What a click in the view of the parts does. */
export type PickedBy =
  | { type: "clickLevel"; shape: number; key: string; add?: boolean; take?: boolean }
  | { type: "clickRegion"; id: number; add?: boolean }
  | { type: "clickWholePart"; shape: number; add?: boolean; take?: boolean }
  | { type: "setSelection"; ids: number[] };

/**
 * What a click on nothing does while shapes are picked, in the 3D view and on the drawing alike: it clears the selection, unless a
 * key is held, which may be the start of picking more, or a step is open, whose shapes a stray click must not take away.
 */
export function nothingClicked(click: { add: boolean; take: boolean; stepOpen: boolean }): { type: "setSelection"; ids: [] } | null {
  return click.add || click.take || click.stepOpen ? null : { type: "setSelection", ids: [] };
}

/**
 * What a click on a face does while shapes are picked, or null for nothing: a level is clicked as in the drawing; the part's outer
 * wall, its `outline`, as the outline's line is in the drawing, which takes the part whole; another target is a shape's click, which
 * Shift only puts in and Ctrl only takes out; a face that is no target does nothing; a click on nothing clears the selection, with
 * nothing open and no key held.
 */
export function faceAction(click: { aim: Aim | null; onPart: boolean; add: boolean; take: boolean; picked: boolean; stepOpen: boolean; outline?: number }): PickedBy | null {
  if (!click.onPart) return nothingClicked(click);
  if (!click.aim || "reason" in click.aim) return null;
  const { shape, key } = click.aim.target;
  const keys = { ...(click.add ? { add: true } : {}), ...(click.take ? { take: true } : {}) };
  if (key !== undefined) return { type: "clickLevel", shape, key, ...keys };
  if (shape === click.outline) return { type: "clickWholePart", shape, ...keys };
  if (click.take) return click.picked ? { type: "clickRegion", id: shape } : null;
  if (click.add) return click.picked ? null : { type: "clickRegion", id: shape, add: true };
  return { type: "clickRegion", id: shape };
}

/** What the table of a part's faces was worked out from: when none of it is another, the table holds. */
export interface TableSource {
  /** The drawing's shapes, all of them. */
  all: readonly DesignRegion[];
  /** The part's file as read, if it is, and its body. */
  file: object | undefined;
  body: number | undefined;
  thickness: number;
  /** The view's triangles of the part. */
  mesh: Float32Array;
}

/** A part's table of faces, with the shapes of the part and its outline it was worked out with. */
export interface PickTable {
  regions: DesignRegion[];
  outline: number | undefined;
  table: FaceTable;
}

/**
 * A keeper of each part's table, made by `make` when first asked for and again only when what it was made from is another: so that
 * pointing at a part asks for nothing over all its faces or the drawing's shapes.
 */
export function tableCache(make: (id: number) => PickTable | undefined): (id: number, source: TableSource) => PickTable | undefined {
  const kept = new Map<number, { source: TableSource; made: PickTable }>();
  const same = (a: TableSource, b: TableSource) => a.all === b.all && a.file === b.file && a.body === b.body && a.thickness === b.thickness && a.mesh === b.mesh;
  return (id, source) => {
    const had = kept.get(id);
    if (had && same(had.source, source)) return had.made;
    const made = make(id);
    if (made) kept.set(id, { source, made });
    else kept.delete(id);
    return made;
  };
}

/** The outline of a part, by its shapes: what takes the part whole. Undefined for a part without one, or whose outline is lost. */
export const partOutline = (regions: readonly DesignRegion[]): DesignRegion | undefined => regions.find((region) => region.feature?.kind === "outline" && !region.feature.lost);

/**
 * What a double click on a part does while shapes are picked: the part whole, by its outline. Null for a part without one, or whose
 * outline the open step cannot cut and does not hold (`yields`).
 */
export function wholeAction(regions: readonly DesignRegion[], yields: (shape: number) => boolean = () => false): { type: "clickWholePart"; shape: number; sure: true } | null {
  const outline = partOutline(regions);
  return outline && !yields(outline.id) ? { type: "clickWholePart", shape: outline.id, sure: true } : null;
}
