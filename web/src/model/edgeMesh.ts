// A small part for tests that run the core itself: a block with a pocket in each of the faces asked for, as nine numbers a triangle, built
// as `plateMesh` builds its plate. Each face is made flat (its outer rectangle at height 0, a pocket below it) and put in its place by a
// turn, never a mirror, so that a face that looks out of the block still does. Test only.

type Pt = [number, number];
type P3 = [number, number, number];
type Tri = [P3, P3, P3];

/** A rectangular pocket in a face: from `u0, v0` to `u1, v1` across the face as it is seen from outside, `depth` deep. */
export type Pocket = [number, number, number, number, number];

/** A round hole in a face: its centre across and up the face as it is seen from outside, its radius and its depth. */
export type Round = [number, number, number, number];

/** The faces a block has pockets in: a block `w` wide along x, `d` deep along y and `h` high along z. */
export interface Pockets {
  top?: Pocket | Round;
  bottom?: Pocket | Round;
  front?: Pocket | Round;
  back?: Pocket | Round;
  left?: Pocket | Round;
  right?: Pocket | Round;
}

const rect = (x0: number, y0: number, x1: number, y1: number): Pt[] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];

function band(a: Pt[], za: number, b: Pt[], zb: number): Tri[] {
  return a.flatMap((_, i) => {
    const j = (i + 1) % a.length;
    return [
      [[a[i][0], a[i][1], za], [a[j][0], a[j][1], za], [b[j][0], b[j][1], zb]],
      [[a[i][0], a[i][1], za], [b[j][0], b[j][1], zb], [b[i][0], b[i][1], zb]],
    ] as Tri[];
  });
}

function lid(r: Pt[], z: number): Tri[] {
  const [a, b, c, d] = r.map(([x, y]): P3 => [x, y, z]);
  return [[a, b, c], [a, c, d]];
}

/** A run of a face's triangles as a reader names it, in the face's own axes: a plane, or the wall of a round hole by its centre and radius. */
type Run = { tris: Tri[]; wall?: { at: Pt; r: number } };

/** A face `a` by `b` seen from outside, its plane at height 0, with a round hole in it: the face is laid from its four corners, each joined to the quarter of the hole that faces it. */
function faceWithHole(a: number, b: number, [cx, cy, r, depth]: Round): Run[] {
  const n = 64;
  const hole: Pt[] = Array.from({ length: n }, (_, i) => [cx + r * Math.cos((2 * Math.PI * i) / n), cy + r * Math.sin((2 * Math.PI * i) / n)]);
  const corners = rect(0, 0, a, b);
  const at = ([x, y]: Pt): P3 => [x, y, 0];
  const out: Tri[] = [];
  for (const [k, quarter] of [[2, 0], [3, 1], [0, 2], [1, 3]] as const) {
    const corner = corners[k];
    for (let i = (quarter * n) / 4; i < ((quarter + 1) * n) / 4; i++) out.push([at(corner), at(hole[(i + 1) % n]), at(hole[i])]);
    out.push([at(corner), at(corners[(k + 1) % 4]), at(hole[(((quarter + 1) * n) / 4) % n])]);
  }
  const floor: Tri[] = hole.slice(1, -1).map((p, i) => [[hole[0][0], hole[0][1], -depth], [p[0], p[1], -depth], [hole[i + 2][0], hole[i + 2][1], -depth]]);
  return [{ tris: out }, { tris: band(hole, 0, hole, -depth), wall: { at: [cx, cy], r } }, { tris: floor }];
}

/** A face `a` by `b` seen from outside, its plane at height 0, with a pocket or a round hole in it or none. */
function face(a: number, b: number, pocket: Pocket | Round | undefined): Run[] {
  const outer = rect(0, 0, a, b);
  if (!pocket) return [{ tris: lid(outer, 0) }];
  if (pocket.length === 4) return faceWithHole(a, b, pocket);
  const [u0, v0, u1, v1, depth] = pocket;
  const inner = rect(u0, v0, u1, v1);
  // Each wall of a pocket is a plane of its own.
  const walls = band(inner, 0, inner, -depth);
  return [{ tris: band(outer, 0, inner, 0) }, ...Array.from({ length: 4 }, (_, i) => ({ tris: walls.slice(2 * i, 2 * i + 2) })), { tris: lid(inner, -depth) }];
}

/** A face of a part as a reader hands it on: its triangles' place in the file's list, and what it is. */
export type BlockFace = { first: number; count: number } & ({ kind: "plane"; normal: P3 } | { kind: "cylinder"; axis: P3; at: P3; radius: number; sweep: number; reversed: boolean });

/**
 * The block `w` by `d` by `h`, its lower left corner at the origin, with the pockets asked for: its triangles, and its faces as a
 * reader gives them (with which the core tells a round hole from a pocket).
 */
export function blockPart(w: number, d: number, h: number, pockets: Pockets): { mesh: Float32Array; faces: BlockFace[] } {
  // Each face: its size, and where a point of it (u, v) and the way out of it (n) lie in the block.
  const faces: [Pockets[keyof Pockets], number, number, (u: number, v: number, n: number) => P3][] = [
    [pockets.top, w, d, (u, v, n) => [u, v, h + n]],
    [pockets.bottom, w, d, (u, v, n) => [u, d - v, -n]],
    [pockets.front, w, h, (u, v, n) => [u, -n, v]],
    [pockets.back, w, h, (u, v, n) => [w - u, d + n, v]],
    [pockets.right, d, h, (u, v, n) => [w + n, u, v]],
    [pockets.left, d, h, (u, v, n) => [-n, d - u, v]],
  ];
  return builtPart(faces);
}

/** One face of a part to be built: what is in it, its size, and where a point of it (u, v) and the way out of it (n) lie in the part. */
export type BuiltFace = [Pocket | Round | undefined, number, number, (u: number, v: number, n: number) => [number, number, number]];

/** The triangles and faces of a part made of flat rectangles, each put in its place by a turn: see `blockPart`. */
export function builtPart(faces: readonly BuiltFace[]): { mesh: Float32Array; faces: BlockFace[] } {
  const tris: Tri[] = [];
  const said: BlockFace[] = [];
  for (const [pocket, a, b, place] of faces) {
    const put = (t: Tri): Tri => t.map(([u, v, n]) => place(u, v, n)) as Tri;
    const origin = place(0, 0, 0);
    const out = place(0, 0, 1).map((v, i) => v - origin[i]) as P3;
    for (const run of face(a, b, pocket)) {
      const placed = run.tris.map(put);
      const first = tris.length;
      tris.push(...placed);
      if (run.wall) said.push({ first, count: placed.length, kind: "cylinder", axis: out, at: place(run.wall.at[0], run.wall.at[1], 0), radius: run.wall.r, sweep: 2 * Math.PI, reversed: true });
      else {
        const [p, q, r] = placed[0];
        const [u, v] = [q.map((x, i) => x - p[i]), r.map((x, i) => x - p[i])];
        const cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        const long = Math.hypot(...cross);
        said.push({ first, count: placed.length, kind: "plane", normal: cross.map((x) => x / long + 0) as P3 });
      }
    }
  }
  return { mesh: Float32Array.from(tris.flat(2)), faces: said };
}

/** The triangles of a block `w` by `d` by `h` with the pockets asked for: see `blockPart`. */
export const blockMesh = (w: number, d: number, h: number, pockets: Pockets): Float32Array => blockPart(w, d, h, pockets).mesh;
