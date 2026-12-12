// The stretch of a ring that a bevel or rounding runs along when it does not go all the way round (`EdgeShape.along`): its points,
// its length, its middle, and how near a point is to it. Places are counted as for tabs kept free: edge index plus fraction along
// that edge, forward in the order of the stored points from `from` to `to`, round past the last point when `to` < `from`
// (`Design::placed_stretch` in the core). Free of the window, so that it can be tested; everything that takes an edge shape's
// stretch for its edge asks it here.

import type { DesignRegion, EdgeAlong, Feature, Ring } from "../core/types";

type Pt = [number, number];

/** How far past an end a place may lie and still be in the stretch, in edges. */
const EPS = 1e-6;

/** The stretch a shape's bevel runs along, or undefined for one that goes all the way round (and for any shape that is no edge). */
export const alongOf = (feature: Pick<Feature, "kind" | "edge"> | undefined | null): EdgeAlong | undefined => (feature?.kind === "edge" ? feature.edge?.along : undefined);

/** Whether a shape is a bevel or rounding along part of its rim only. */
export const isPartialEdge = (feature: Pick<Feature, "kind" | "edge"> | undefined | null): boolean => alongOf(feature) !== undefined;

/** The point of a place on a ring: edge `floor(at)`, `at - floor(at)` of the way along it, the last edge back to the first point. */
function pointAt(ring: Ring, at: number): Pt {
  const n = ring.length;
  const i = Math.floor(at);
  const f = at - i;
  const a = ring[((i % n) + n) % n];
  const b = ring[(((i + 1) % n) + n) % n];
  return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
}

/**
 * Whether a stretch is one on an `n`-point ring: both places numbers from 0 to below `n`, and two places apart. The core refuses a file
 * with any other (NaN, a negative place, one at or past the ring's number of points, `from` equal to `to`), so the page never meets one
 * from a project it holds; where it does, the stretch is nothing: no points, no length, never near, never picked.
 */
export function validAlong(along: EdgeAlong, n: number): boolean {
  const ok = (v: number) => Number.isFinite(v) && v >= 0 && v < n;
  return n >= 2 && ok(along.from) && ok(along.to) && along.from !== along.to;
}

/** How many edges of the ring the stretch covers, as a number of edges and fractions. */
export function stretchSpan(along: EdgeAlong, n: number): number {
  return along.to >= along.from ? along.to - along.from : along.to + n - along.from;
}

/**
 * The points of the stretch, in the ring's own units: from the point of `from` along the stored points to the point of `to`. No points for a stretch that is
 * none on the ring (`validAlong`).
 */
export function stretchPoints(ring: Ring, along: EdgeAlong): Pt[] {
  const n = ring.length;
  if (!validAlong(along, n)) return [];
  const span = stretchSpan(along, n);
  const out: Pt[] = [pointAt(ring, along.from)];
  for (let i = Math.floor(along.from) + 1; i < along.from + span - EPS; i++) out.push([ring[i % n][0], ring[i % n][1]]);
  out.push(pointAt(ring, along.to));
  return out;
}

/** The length of a polyline. */
export function lineLength(points: readonly Pt[]): number {
  let sum = 0;
  for (let i = 1; i < points.length; i++) sum += Math.hypot(points[i][0] - points[i - 1][0], points[i][1] - points[i - 1][1]);
  return sum;
}

/** The stretch of a ring: its points and its length. */
export function stretchOf(ring: Ring, along: EdgeAlong): { points: Pt[]; length: number } {
  const points = stretchPoints(ring, along);
  return { points, length: lineLength(points) };
}

/** The length of the stretch a shape's bevel runs along, mm, or undefined for a shape that has none. */
export function stretchLength(region: Pick<DesignRegion, "outer" | "feature">): number | undefined {
  const along = alongOf(region.feature);
  return along ? stretchOf(region.outer, along).length : undefined;
}

/** The point half way along a polyline, by its length. */
export function lineMiddle(points: readonly Pt[]): Pt {
  if (points.length === 0) return [0, 0];
  let half = lineLength(points) / 2;
  for (let i = 1; i < points.length; i++) {
    const length = Math.hypot(points[i][0] - points[i - 1][0], points[i][1] - points[i - 1][1]);
    if (half <= length && length > 0) {
      const t = half / length;
      return [points[i - 1][0] + (points[i][0] - points[i - 1][0]) * t, points[i - 1][1] + (points[i][1] - points[i - 1][1]) * t];
    }
    half -= length;
  }
  return [points[points.length - 1][0], points[points.length - 1][1]];
}

/**
 * The two ticks that mark a stretch's ends, each a short segment square to the line, `half` long to each side of it: the ends' points
 * and the line's direction there. Empty for a line with no length.
 */
export function stretchTicks(points: readonly Pt[], half: number): [Pt, Pt][] {
  const ends: [Pt, Pt][] = [];
  const tick = (at: Pt, to: Pt) => {
    const [dx, dy] = [to[0] - at[0], to[1] - at[1]];
    const length = Math.hypot(dx, dy);
    if (length === 0) return;
    const [nx, ny] = [(-dy / length) * half, (dx / length) * half];
    ends.push([[at[0] - nx, at[1] - ny], [at[0] + nx, at[1] + ny]]);
  };
  if (points.length < 2) return ends;
  // The first segment with a length, and the last one.
  const first = points.findIndex((p, i) => i > 0 && (p[0] !== points[0][0] || p[1] !== points[0][1]));
  const last = points.length - 1;
  let before = last - 1;
  while (before > 0 && points[before][0] === points[last][0] && points[before][1] === points[last][1]) before--;
  if (first > 0) tick(points[0], points[first]);
  tick(points[last], points[before]);
  return ends;
}

/** Whether a place of an `n`-point ring lies in the stretch, its ends included. */
export function inStretch(along: EdgeAlong, n: number, at: number): boolean {
  if (!validAlong(along, n) || !Number.isFinite(at)) return false;
  const wrapped = ((at % n) + n) % n;
  const offset = (((wrapped - along.from) % n) + n) % n;
  return offset <= stretchSpan(along, n) + EPS || offset >= n - EPS;
}

/**
 * How far a point lies from a ring's line, in the ring's units, counted only where the nearest place of the ring to it is in the
 * stretch: Infinity where the nearest place is on the rest of the ring. So a point beside the rest of the rim, or past the stretch's
 * end, is not near the stretch, which is how it is told from a bevel along the whole ring.
 */
export function distanceToStretch(ring: Ring, along: EdgeAlong, x: number, y: number): number {
  const n = ring.length;
  if (!validAlong(along, n)) return Infinity;
  let [best, place] = [Infinity, 0];
  for (let i = 0; i < n; i++) {
    const [ax, ay] = ring[i];
    const [bx, by] = ring[(i + 1) % n];
    const [dx, dy] = [bx - ax, by - ay];
    const length = dx * dx + dy * dy;
    const t = length === 0 ? 0 : Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / length));
    const d = Math.hypot(x - ax - t * dx, y - ay - t * dy);
    if (d < best - 1e-9) [best, place] = [d, i + t];
  }
  return inStretch(along, n, place) ? best : Infinity;
}
