// Which triangles of a part are of a thread drawn on it: its grooves, and what lies between them, the crests, which the list of
// grooves does not name. A click anywhere on a thread is a click on it. Free of the window and of the core.

import type { DrawnThread } from "../core/types";

/** How far a triangle may stand past the thread's crest, root or ends and still be of it, mm: how triangles lie on a round face. */
const SLACK = 0.05;
/** A face that looks along the bar more than this is an end or a shoulder, not the thread. */
const END_FACE = 0.999;

export interface PartMesh {
  triangles: Float32Array;
  at: [number, number, number];
}

/**
 * By triangle of the part's mesh, the thread it is of, counted from 1, or 0 for none. `grooves` is the list's own `of`; `axis` where
 * the bar's axis lies across it, along Y and Z, in the mesh's own places once `at` is added.
 */
export function threadTriangles(mesh: PartMesh, grooves: readonly number[], threads: readonly DrawnThread[], axis: [number, number]): Uint16Array {
  const { triangles, at } = mesh;
  const count = triangles.length / 9;
  const of = new Uint16Array(count);
  if (threads.length === 0) return of;
  let low = Infinity;
  for (let i = 0; i < triangles.length; i += 3) low = Math.min(low, triangles[i] + at[0]);
  const byGroove = new Map(threads.flatMap((thread, t) => thread.grooves.map((groove) => [groove, t + 1] as const)));
  const [y0, z0] = [at[1] - axis[0], at[2] - axis[1]];
  for (let i = 0; i < count; i++) {
    const own = byGroove.get((grooves[i] ?? 0) - 1);
    if (own) {
      of[i] = own;
      continue;
    }
    const o = i * 9;
    let [from, to, least, most] = [Infinity, -Infinity, Infinity, -Infinity];
    for (let k = 0; k < 9; k += 3) {
      const x = triangles[o + k] + at[0] - low;
      const r = Math.hypot(triangles[o + k + 1] + y0, triangles[o + k + 2] + z0);
      [from, to, least, most] = [Math.min(from, x), Math.max(to, x), Math.min(least, r), Math.max(most, r)];
    }
    const found = threads.findIndex((thread) => from >= thread.from - SLACK && to <= thread.to + SLACK && least >= thread.root / 2 - SLACK && most <= thread.crest / 2 + SLACK);
    if (found < 0) continue;
    const [ax, ay, az] = [triangles[o + 3] - triangles[o], triangles[o + 4] - triangles[o + 1], triangles[o + 5] - triangles[o + 2]];
    const [bx, by, bz] = [triangles[o + 6] - triangles[o], triangles[o + 7] - triangles[o + 1], triangles[o + 8] - triangles[o + 2]];
    const normal = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
    if (Math.abs(normal[0]) > END_FACE * Math.hypot(...normal)) continue;
    of[i] = found + 1;
  }
  return of;
}
