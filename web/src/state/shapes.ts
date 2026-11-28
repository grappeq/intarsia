// Shapes drawn in the app: rectangles, ellipses and regular polygons, each
// made as an outline of straight runs, like an imported one, in the design's
// millimetres with Y up, counter-clockwise; and open lines, drawn point by
// point.

import type { Ring } from "../core/types";

type Point = [number, number];

/** How closely straight runs follow a curve, mm. The core's `FLATTEN_TOLERANCE`, which imported curves get. */
export const FLATTEN = 0.01;
/** The smallest a drawn shape can be, across and up, mm. */
export const SMALLEST_DRAWN = 0.5;
/** Shift turns a polygon in steps of this, degrees. */
export const TURN_STEP = 15;

export type DrawTool = "rectangle" | "ellipse" | "polygon" | "line";

/** What the drawing tools take besides the drag. */
export interface DrawOptions {
  /** Radius of a rectangle's corners, mm. 0 leaves them sharp. */
  corner: number;
  /** Sides of a polygon. */
  sides: number;
}

export const DEFAULT_DRAW_OPTIONS: DrawOptions = { corner: 0, sides: 6 };

/** Limits of the options: the fewest and the most sides of a polygon. */
export const DRAW_LIMITS = { sides: [3, 100] } as const;

/** How many straight runs an arc of this radius and sweep (radians) takes. */
function arcSteps(radius: number, sweep: number): number {
  if (!(radius > FLATTEN)) return 1;
  return Math.max(1, Math.ceil(sweep / (2 * Math.acos(1 - FLATTEN / radius))));
}

/** Drops points that repeat the one before them, and a last one that repeats the first. */
function tidy(ring: Ring): Ring {
  const out: Ring = [];
  for (const p of ring) {
    const last = out[out.length - 1];
    if (!last || Math.hypot(p[0] - last[0], p[1] - last[1]) > 1e-9) out.push(p);
  }
  while (out.length > 1 && Math.hypot(out[0][0] - out[out.length - 1][0], out[0][1] - out[out.length - 1][1]) <= 1e-9) out.pop();
  return out;
}

/** A rectangle from its left, bottom, right and top. `corner` rounds its corners, by no more than half its shorter side. */
export function rectangleRing(x0: number, y0: number, x1: number, y1: number, corner = 0): Ring {
  const r = Math.max(0, Math.min(corner, (x1 - x0) / 2, (y1 - y0) / 2));
  if (!(r > 0)) {
    return [
      [x0, y0],
      [x1, y0],
      [x1, y1],
      [x0, y1],
    ];
  }
  const steps = arcSteps(r, Math.PI / 2);
  // The middle of each corner's arc, and the angle the arc starts at, in quarter turns.
  const corners: [number, number, number][] = [
    [x1 - r, y0 + r, 3],
    [x1 - r, y1 - r, 0],
    [x0 + r, y1 - r, 1],
    [x0 + r, y0 + r, 2],
  ];
  const ring: Ring = [];
  for (const [cx, cy, quarter] of corners) {
    // The ends of an arc are put on the sides exactly, so that the sides run dead straight.
    const unit = (k: number): Point => [[1, 0, -1, 0][k % 4], [0, 1, 0, -1][k % 4]];
    for (let i = 0; i <= steps; i++) {
      const [ux, uy] =
        i === 0 ? unit(quarter) : i === steps ? unit(quarter + 1) : [Math.cos(((quarter + i / steps) * Math.PI) / 2), Math.sin(((quarter + i / steps) * Math.PI) / 2)];
      ring.push([cx + r * ux, cy + r * uy]);
    }
  }
  return tidy(ring);
}

/** An ellipse that fills the box from its left, bottom, right and top. */
export function ellipseRing(x0: number, y0: number, x1: number, y1: number): Ring {
  const rx = (x1 - x0) / 2;
  const ry = (y1 - y0) / 2;
  const cx = (x0 + x1) / 2;
  const cy = (y0 + y1) / 2;
  // A multiple of four, so that the outline touches all four sides of its box.
  const quarter = Math.max(3, arcSteps(Math.max(rx, ry), Math.PI / 2));
  const ring: Ring = [];
  for (let i = 0; i < 4 * quarter; i++) {
    const k = i % quarter;
    const q = Math.floor(i / quarter);
    const t = (i * Math.PI) / (2 * quarter);
    const cos = k === 0 ? [1, 0, -1, 0][q] : Math.cos(t);
    const sin = k === 0 ? [0, 1, 0, -1][q] : Math.sin(t);
    ring.push([cx + rx * cos, cy + ry * sin]);
  }
  return ring;
}

/** A regular polygon: `sides` corners at `radius` from the middle, the first in the direction `angle` (radians, counter-clockwise from +X). */
export function polygonRing(cx: number, cy: number, radius: number, sides: number, angle: number): Ring {
  const n = Math.max(3, Math.round(sides));
  return Array.from({ length: n }, (_, i): Point => {
    const t = angle + (2 * Math.PI * i) / n;
    return [cx + radius * Math.cos(t), cy + radius * Math.sin(t)];
  });
}

/**
 * The outline a drag from `from` to `to` draws with a tool, or null while it
 * is too small to be a shape.
 *
 * A rectangle or an ellipse fills the box between the two points; `even`
 * (Shift) makes it a square or a circle, and `centred` (Ctrl) draws it about
 * `from`. A polygon has its middle at `from` and its first corner at `to`;
 * `even` turns it in steps of 15°.
 */
export function drawnRing(tool: DrawTool, options: DrawOptions, from: Point, to: Point, even: boolean, centred: boolean): Ring | null {
  const [ax, ay] = from;
  const dx = to[0] - ax;
  const dy = to[1] - ay;

  if (tool === "polygon") {
    const radius = Math.hypot(dx, dy);
    if (radius < SMALLEST_DRAWN / 2) return null;
    let angle = Math.atan2(dy, dx);
    if (even) {
      const step = (TURN_STEP * Math.PI) / 180;
      angle = Math.round(angle / step) * step;
    }
    return polygonRing(ax, ay, radius, options.sides, angle);
  }

  // How far the shape reaches from `from`, across and up.
  let w = Math.abs(dx);
  let h = Math.abs(dy);
  if (even) w = h = Math.max(w, h);
  const x0 = centred || dx < 0 ? ax - w : ax;
  const y0 = centred || dy < 0 ? ay - h : ay;
  const x1 = centred || dx >= 0 ? ax + w : ax;
  const y1 = centred || dy >= 0 ? ay + h : ay;
  if (x1 - x0 < SMALLEST_DRAWN || y1 - y0 < SMALLEST_DRAWN) return null;
  return tool === "rectangle" ? rectangleRing(x0, y0, x1, y1, options.corner) : ellipseRing(x0, y0, x1, y1);
}

/**
 * Where the next point of a line goes when the pointer is at `to`: there,
 * or with `even` (Shift) in the nearest direction of 15° from the last point,
 * as far from it as the pointer is.
 */
export function linePoint(points: Ring, to: Point, even: boolean): Point {
  const last = points[points.length - 1];
  if (!even || !last) return to;
  const [dx, dy] = [to[0] - last[0], to[1] - last[1]];
  const step = (TURN_STEP * Math.PI) / 180;
  const angle = Math.round(Math.atan2(dy, dx) / step) * step;
  const length = Math.hypot(dx, dy);
  // The quarter turns come out exact, so that a line drawn straight is straight.
  const quarter = Math.round(angle / (Math.PI / 2));
  const exact = Math.abs(angle - (quarter * Math.PI) / 2) < 1e-9;
  const k = ((quarter % 4) + 4) % 4;
  const [cos, sin] = exact ? [[1, 0, -1, 0][k], [0, 1, 0, -1][k]] : [Math.cos(angle), Math.sin(angle)];
  return [last[0] + length * cos, last[1] + length * sin];
}

/** What is done to a line while it is drawn: a click adds a point, Backspace takes the last one back. */
export type LineStep = { type: "add"; to: Point; even: boolean; within?: number } | { type: "back" };

/**
 * The points of a line being drawn after a step. A click on the last point
 * adds nothing: the second click of a double click lands there, or `within`
 * of there, mm, as far as a hand moves between the two.
 */
export function lineAfter(points: Ring, step: LineStep): Ring {
  if (step.type === "back") return points.slice(0, -1);
  const next = linePoint(points, step.to, step.even);
  const last = points[points.length - 1];
  if (last && Math.hypot(next[0] - last[0], next[1] - last[1]) <= Math.max(step.within ?? 0, 1e-9)) return points;
  return [...points, next];
}

/** The line as it is added to the drawing, or null while it is no line yet: fewer than two points, or shorter than the smallest shape. */
export function drawnLine(points: Ring): Ring | null {
  const out: Ring = [];
  for (const p of points) {
    const last = out[out.length - 1];
    if (!last || Math.hypot(p[0] - last[0], p[1] - last[1]) > 1e-9) out.push(p);
  }
  let length = 0;
  for (let i = 1; i < out.length; i++) length += Math.hypot(out[i][0] - out[i - 1][0], out[i][1] - out[i - 1][1]);
  return out.length >= 2 && length >= SMALLEST_DRAWN ? out : null;
}

/** Where a point of a line was put: on a point that is there already, on a line, or where the pointer is. */
export interface Snap {
  point: Point;
  to: "point" | "line" | null;
}

/** The points and stretches of what is drawn, laid out so that those near a place are found without looking at them all. */
export interface SnapIndex {
  points: Point[];
  stretches: [Point, Point][];
  /** Null for a drawing small enough to look through whole. */
  grid: {
    x0: number;
    y0: number;
    cell: number;
    nx: number;
    ny: number;
    points: Map<number, number[]>;
    stretches: Map<number, number[]>;
    /** Stretches too long to file under every cell they cross: always looked at. */
    long: number[];
  } | null;
}

/** A stretch filed under more cells than this is kept apart instead. */
const LONG_STRETCH = 64;
/** A place whose surroundings cover more cells than this is looked up in the whole drawing. */
const MOST_CELLS = 4096;

/**
 * What a point of a line can snap to in `shapes`: every point, and every
 * stretch between two of them. With `least` points or more they are filed
 * in a grid of about four to a cell; below that, looking through them all is
 * as fast.
 */
export function snapIndex(shapes: { outer: Ring; holes: Ring[]; open?: boolean }[], least = 2000): SnapIndex {
  const points: Point[] = [];
  const stretches: [Point, Point][] = [];
  const take = (run: Ring, closed: boolean) => {
    for (const q of run) points.push(q);
    const count = closed ? run.length : run.length - 1;
    for (let i = 0; i < count; i++) stretches.push([run[i], run[(i + 1) % run.length]]);
  };
  for (const shape of shapes) {
    take(shape.outer, !shape.open);
    for (const hole of shape.holes) take(hole, true);
  }
  if (points.length < Math.max(least, 1)) return { points, stretches, grid: null };
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const [x, y] of points) {
    if (x < x0) x0 = x;
    if (y < y0) y0 = y;
    if (x > x1) x1 = x;
    if (y > y1) y1 = y;
  }
  if (![x0, y0, x1, y1].every(Number.isFinite)) return { points, stretches, grid: null };
  const [w, h] = [x1 - x0, y1 - y0];
  const cell = Math.sqrt((w * h * 4) / points.length) || (Math.max(w, h) * 4) / points.length || 1;
  const nx = Math.min(Math.floor(w / cell) + 1, 4096);
  const ny = Math.min(Math.floor(h / cell) + 1, 4096);
  const grid = { x0, y0, cell, nx, ny, points: new Map<number, number[]>(), stretches: new Map<number, number[]>(), long: [] as number[] };
  const file = (into: Map<number, number[]>, key: number, i: number) => {
    const there = into.get(key);
    if (there) there.push(i);
    else into.set(key, [i]);
  };
  const col = (x: number) => Math.max(0, Math.min(nx - 1, Math.floor((x - x0) / cell)));
  const row = (y: number) => Math.max(0, Math.min(ny - 1, Math.floor((y - y0) / cell)));
  points.forEach((q, i) => file(grid.points, row(q[1]) * nx + col(q[0]), i));
  stretches.forEach(([a, b], i) => {
    const [c0, c1] = [col(Math.min(a[0], b[0])), col(Math.max(a[0], b[0]))];
    const [r0, r1] = [row(Math.min(a[1], b[1])), row(Math.max(a[1], b[1]))];
    if ((c1 - c0 + 1) * (r1 - r0 + 1) > LONG_STRETCH) return void grid.long.push(i);
    for (let r = r0; r <= r1; r++) for (let c = c0; c <= c1; c++) file(grid.stretches, r * nx + c, i);
  });
  return { points, stretches, grid };
}

/** The points and the stretches of `index` that can be within `within` of `to`, by their numbers; null for all of them. */
function near(index: SnapIndex, to: Point, within: number): { points: number[]; stretches: number[] } | null {
  const g = index.grid;
  if (!g) return null;
  const c0 = Math.floor((to[0] - within - g.x0) / g.cell);
  const c1 = Math.floor((to[0] + within - g.x0) / g.cell);
  const r0 = Math.floor((to[1] - within - g.y0) / g.cell);
  const r1 = Math.floor((to[1] + within - g.y0) / g.cell);
  if (!(within >= 0) || ![c0, c1, r0, r1].every(Number.isFinite)) return null;
  // Nothing lies left of the first column or below the first row.
  if (c1 < 0 || r1 < 0) return { points: [], stretches: g.long };
  // What lies beyond the last column or row was filed there, however far out it is: a grid has no more than so many.
  const into = (i: number, n: number) => Math.max(0, Math.min(n - 1, i));
  const [ca, cb, ra, rb] = [into(c0, g.nx), into(c1, g.nx), into(r0, g.ny), into(r1, g.ny)];
  if ((cb - ca + 1) * (rb - ra + 1) > MOST_CELLS) return null;
  const found = { points: [] as number[], stretches: [...g.long] };
  for (let r = ra; r <= rb; r++)
    for (let c = ca; c <= cb; c++) {
      const key = r * g.nx + c;
      const points = g.points.get(key);
      if (points) for (const i of points) found.points.push(i);
      const stretches = g.stretches.get(key);
      if (stretches) for (const i of stretches) found.stretches.push(i);
    }
  return found;
}

/**
 * Where a point of a line goes with the pointer at `to`, snapped to what
 * `index` holds: to the nearest point within `within`, mm, or failing that
 * to the nearest place on a stretch. `own` are the points of the line being
 * drawn: all but its last are snapped to as well, so that it can close on
 * itself or meet itself, and so are its stretches but the last, which the
 * new point continues. Points win over stretches: a corner is what is meant
 * near one. Of two as near, the one drawn first.
 *
 * With `even` (Shift) the point keeps to steps of 15° from the last one: it
 * still goes to a point that is within reach of where that puts it, so that
 * a line can be closed, and otherwise along its direction to where that
 * crosses a stretch.
 */
export function placePoint(index: SnapIndex, own: Ring, to: Point, within: number, even = false): Snap {
  const last = own[own.length - 1];
  const straight = even && last !== undefined;
  const at = straight ? linePoint(own, to, true) : to;
  if (!(within > 0)) return { point: at, to: null };
  const far = (p: Point) => Math.hypot(p[0] - at[0], p[1] - at[1]);
  const around = near(index, at, within);
  const earlier = own.slice(0, -1);

  let best: Point | null = null;
  let bestFar = Infinity;
  let bestOrder = Infinity;
  const offer = (p: Point, order: number) => {
    const d = far(p);
    if (d <= within && (d < bestFar || (d === bestFar && order < bestOrder))) [best, bestFar, bestOrder] = [p, d, order];
  };
  if (around) for (const i of around.points) offer(index.points[i], i);
  else index.points.forEach(offer);
  earlier.forEach((p, i) => offer(p, index.points.length + i));
  if (best) return { point: [best[0], best[1]], to: "point" };

  // The place on a stretch from a to b: the nearest to the pointer, or with Shift where the line's direction crosses it.
  const from = last ?? at;
  const [ux, uy] = [at[0] - from[0], at[1] - from[1]];
  if (straight && !(Math.hypot(ux, uy) > 0)) return { point: at, to: null };
  const on = (a: Point, b: Point): Point | null => {
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    if (straight) {
      const across = ux * dy - uy * dx;
      // Running the same way, however short the stretch: nothing to cross.
      if (Math.abs(across) <= 1e-9 * Math.hypot(ux, uy) * Math.hypot(dx, dy)) return null;
      const s = ((a[0] - from[0]) * dy - (a[1] - from[1]) * dx) / across;
      const t = ((a[0] - from[0]) * uy - (a[1] - from[1]) * ux) / across;
      // Ahead of the last point, not on it: a stretch that ends there is not crossed.
      if (!(s > 1e-9) || t < 0 || t > 1) return null;
      return [from[0] + s * ux, from[1] + s * uy];
    }
    const length2 = dx * dx + dy * dy;
    if (!(length2 > 0)) return null;
    const t = Math.max(0, Math.min(1, ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / length2));
    return [a[0] + t * dx, a[1] + t * dy];
  };
  const stretch = ([a, b]: [Point, Point], order: number) => {
    const p = on(a, b);
    if (p) offer(p, order);
  };
  if (around) for (const i of around.stretches) stretch(index.stretches[i], i);
  else index.stretches.forEach(stretch);
  for (let i = 0; i + 1 < earlier.length; i++) stretch([earlier[i], earlier[i + 1]], index.stretches.length + i);
  return best ? { point: best, to: "line" } : { point: at, to: null };
}

/** `placePoint` for shapes that are looked through whole each time: for a few of them. */
export function snapPoint(shapes: { outer: Ring; holes: Ring[]; open?: boolean }[], own: Ring, to: Point, within: number): Snap {
  return placePoint(snapIndex(shapes, Infinity), own, to, within);
}

/** Whether two stretches of an outline cross or touch, other than neighbours at the point they share. */
function crossesItself(ring: Ring): boolean {
  const n = ring.length;
  const side = (a: Point, b: Point, c: Point) => Math.sign((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]));
  const within = (a: Point, b: Point, c: Point) =>
    Math.min(a[0], b[0]) - 1e-9 <= c[0] && c[0] <= Math.max(a[0], b[0]) + 1e-9 && Math.min(a[1], b[1]) - 1e-9 <= c[1] && c[1] <= Math.max(a[1], b[1]) + 1e-9;
  for (let i = 0; i < n; i++)
    for (let j = i + 1; j < n; j++) {
      const [a, b, c, d] = [ring[i], ring[(i + 1) % n], ring[j], ring[(j + 1) % n]];
      const neighbours = j === i + 1 || (i === 0 && j === n - 1);
      const [s1, s2, s3, s4] = [side(a, b, c), side(a, b, d), side(c, d, a), side(c, d, b)];
      if (neighbours) {
        // Neighbours share a point: they cross only by running back over each other.
        const [shared, x, y] = j === i + 1 ? [b, a, d] : [a, b, c];
        const back = (x[0] - shared[0]) * (y[0] - shared[0]) + (x[1] - shared[1]) * (y[1] - shared[1]) > 0;
        if (side(x, shared, y) === 0 && back) return true;
        continue;
      }
      if (s1 !== s2 && s3 !== s4) return true;
      if ((s1 === 0 && within(a, b, c)) || (s2 === 0 && within(a, b, d)) || (s3 === 0 && within(c, d, a)) || (s4 === 0 && within(c, d, b))) return true;
    }
  return false;
}

/** Whether a line being drawn has come back to its first point with three corners or more: that ends it. */
export function cameBack(points: Ring): boolean {
  const line = drawnLine(points);
  if (!line || line.length < 4) return false;
  const [first, last] = [line[0], line[line.length - 1]];
  return Math.hypot(first[0] - last[0], first[1] - last[1]) <= 1e-9;
}

/**
 * The outline a drawn line makes when it ends where it began, as one snapped
 * back to its first point does: its points once round, without the last,
 * which repeats the first. Null for a line that stays open, that comes
 * back with fewer than three corners, which encloses nothing, or that
 * crosses itself on the way.
 */
export function closedLine(points: Ring): Ring | null {
  const line = drawnLine(points);
  if (!line || !cameBack(line)) return null;
  const ring = line.slice(0, -1);
  // One that crosses itself has no inside to cut round: it stays a line.
  if (crossesItself(ring)) return null;
  // As large as the smallest shape that can be drawn, across and up.
  for (const k of [0, 1]) {
    const along = ring.map((p) => p[k]);
    if (Math.max(...along) - Math.min(...along) < SMALLEST_DRAWN) return null;
  }
  // Some area: a line that goes out and back along itself is still a line.
  let area = 0;
  for (let i = 0; i < ring.length; i++) {
    const [a, b] = [ring[i], ring[(i + 1) % ring.length]];
    area += a[0] * b[1] - b[0] * a[1];
  }
  return Math.abs(area) / 2 > 1e-6 ? ring : null;
}
