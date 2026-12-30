// The lines of a tool path as the 3D view draws them, and the path of a step that turns the bar wound round it. Free of the window and
// of three.js.
//
// The path is in the tool's own frame: the mill stays on top and the bar turns under it. With the bar turned to T degrees the direction T of
// it is up (0 up as it first lay, 90 the back face). The bar is drawn as it lies at `lie`, so a place the tool is at with the bar at T lies on
// the drawn bar turned back about the axis by T less that lie, and the bar turned by as much brings it under the tool again.

import { PIECE } from "./pathLine";

/** No line drawn round the bar spans more than this, degrees, but on a path so long that `MOST_CHORDS` widens it. */
export const BEND = 6;
/** The most lines a wound path is drawn with. */
export const MOST_CHORDS = 400_000;
/** The lines stand this much above the tool's tip, mm, so that they do not sink into the facets the bar is drawn with. */
export const LIFT = 0.1;
/** Two angles no further apart than this are one, degrees. */
const SAME = 0.01;
const RAD = Math.PI / 180;

/** What a path is wound by: the angles of the bar at the ends of each piece, degrees, the axis, and how the bar drawn lies, radians. */
export interface Wind {
  turned: ArrayLike<number>;
  y: number;
  z: number;
  lie: number;
}

/** The angle a lie (`lieShownKey`) has the bar at, radians. */
function lieAngle(lie: string): number {
  const m = lie.split(",").map(Number);
  return m.length === 9 ? Math.atan2(m[7], m[4]) : 0;
}

/** How `path` is wound; null where no angles came with it, or not two a piece. */
export function windOf(path: ArrayLike<number>, turned: ArrayLike<number> | undefined, axis: { y: number; z: number }, lie: string): Wind | null {
  if (!turned || turned.length === 0 || turned.length * PIECE !== path.length * 2) return null;
  return { turned, y: axis.y, z: axis.z, lie: lieAngle(lie) };
}

/** The bar's angle at the end of the last of the first `moves` moves, and before the first where that begins, degrees. */
export const barAt = ({ turned }: Wind, moves: number): number => turned[moves <= 0 ? 0 : Math.min(moves * 2, turned.length) - 1];

/** Whether a place on the drawn bar's upper side is still on the upper side with the bar turned by `turn`, radians. */
export const staysUp = (turn: number): boolean => Math.cos(turn) > 1e-6;

/** How far the drawn bar is turned to stand at `degrees`, radians. */
export const turnTo = ({ lie }: Wind, degrees: number): number => degrees * RAD - lie;

/** An angle in words, 0 to 359. */
export const angleWords = (degrees: number): string => `${((Math.round(degrees) % 360) + 360) % 360}°`;

/** Whether the bar stands at the end of piece `piece` as at the end of the path, whole turns apart or not. */
export function standsAsAtEnd({ turned }: Wind, piece: number): boolean {
  const off = Math.abs(turned[piece * 2 + 1] - turned[turned.length - 1]) % 360;
  return Math.min(off, 360 - off) <= SAME;
}

/** Where a place of the tool at the end of piece `piece` lies on the drawn bar, and how far it leans there about x, radians. */
export function placeOnBar(wind: Wind, piece: number, at: { x: number; y: number; bit: number }): { x: number; y: number; bit: number; lean: number } {
  const lean = -turnTo(wind, barAt(wind, piece + 1));
  const [y, z] = [at.y - wind.y, at.bit - wind.z];
  const [c, s] = [Math.cos(lean), Math.sin(lean)];
  return { x: at.x, y: wind.y + y * c - z * s, bit: wind.z + y * s + z * c, lean };
}

/**
 * The angle the bar turns from in the air before piece `k`, to the one the piece begins at; that one where it does not turn. A file calls whole turns
 * back, the bar standing still, before it turns an axis that has wound past one: only the rest of such a jump is a turn.
 */
function turnsFrom(turned: ArrayLike<number>, k: number): number {
  const to = turned[k * 2];
  if (k === 0) return to;
  const before = turned[k * 2 - 1];
  const from = Math.abs(before) > 360 && Math.abs(to) <= 360 && Math.abs(to - before) > SAME ? before % 360 : before;
  return Math.abs(to - from) > SAME ? from : to;
}

const chordsOf = (span: number, bend: number): number => Math.max(1, Math.ceil(Math.abs(span) / bend - 1e-4));

/** The span of a line that keeps the path within `most` lines, or, where its pieces alone come near that, not far past them. */
function bendFor(turned: ArrayLike<number>, most: number): number {
  let lines = 0;
  let wide = 0;
  const add = (span: number) => {
    lines++;
    if (span > BEND) wide += span;
  };
  for (let k = 0; k * 2 < turned.length; k++) {
    add(Math.abs(turned[k * 2 + 1] - turned[k * 2]));
    const air = Math.abs(turned[k * 2] - turnsFrom(turned, k));
    if (air > 0) add(air);
  }
  return Math.max(BEND, wide / Math.max(most - lines, most / 4));
}

/** One set of lines of the path: a tool's cuts, or the moves in the air (`tool` null). */
export interface PathSet {
  tool: number | null;
  /** The pieces of the path it has lines of, in the file's order. */
  order: Uint32Array;
  /** How many lines come before each of them, and at the end how many there are; null where each has one. */
  starts: Uint32Array | null;
  /** The two ends of each line, x y z. */
  points: Float32Array;
}

/** Writes lines from one place of the tool to another while the bar turns between two angles; `at` is where in `out`, and the answer where after them. */
function windLines(out: Float32Array, at: number, wind: Wind, path: ArrayLike<number>, ceiling: number, from: number, to: number, a0: number, a1: number, lines: number): number {
  const y0 = path[from + 1] - wind.y;
  const y1 = path[to + 1] - wind.y;
  const z0 = Math.min(path[from + 2], ceiling) - wind.z + LIFT;
  const z1 = Math.min(path[to + 2], ceiling) - wind.z + LIFT;
  for (let n = 0; n <= lines; n++) {
    const f = n / lines;
    const t = (a0 + (a1 - a0) * f) * RAD - wind.lie;
    const [c, s] = [Math.cos(t), Math.sin(t)];
    const y = y0 + (y1 - y0) * f;
    const z = z0 + (z1 - z0) * f;
    const px = path[from] + (path[to] - path[from]) * f;
    const py = wind.y + y * c + z * s;
    const pz = wind.z - y * s + z * c;
    // Each place but the first and the last ends one line and begins the next.
    for (let twice = n === 0 || n === lines ? 1 : 2; twice > 0; twice--) {
      out[at++] = px;
      out[at++] = py;
      out[at++] = pz;
    }
  }
  return at;
}

function flatLine(out: Float32Array, at: number, path: ArrayLike<number>, i: number, ceiling: number): number {
  out[at] = path[i];
  out[at + 1] = path[i + 1];
  out[at + 2] = Math.min(path[i + 2], ceiling);
  out[at + 3] = path[i + 3];
  out[at + 4] = path[i + 4];
  out[at + 5] = Math.min(path[i + 5], ceiling);
  return at + 6;
}

/** The lines of single pieces of the path, wound where `wind` says. */
export function linesOf(path: ArrayLike<number>, pieces: readonly number[], ceiling: number, wind: Wind | null): Float32Array {
  const lines = pieces.map((k) => (wind ? chordsOf(wind.turned[k * 2 + 1] - wind.turned[k * 2], BEND) : 1));
  const out = new Float32Array(lines.reduce((sum, n) => sum + n, 0) * 6);
  let at = 0;
  pieces.forEach((k, n) => {
    const i = k * PIECE;
    at = wind ? windLines(out, at, wind, path, ceiling, i, i + 3, wind.turned[k * 2], wind.turned[k * 2 + 1], lines[n]) : flatLine(out, at, path, i, ceiling);
  });
  return out;
}

/**
 * The path as sets of lines: the cuts a set per tool, in the order the tools first cut, and last the moves in the air. Nothing is drawn above `ceiling`,
 * and no line of a piece of `without`. With `wind` it lies wound on the bar, and a turn in the air between two pieces is an arc among the
 * moves in the air, at the height the tool stands, that comes with the later piece.
 */
export function pathSets(path: ArrayLike<number>, without: ReadonlySet<number>, ceiling: number, wind: Wind | null, most = MOST_CHORDS): PathSet[] {
  const count = path.length / PIECE;
  const turned = wind?.turned;
  const bend = turned ? bendFor(turned, most) : BEND;
  type Draft = { tool: number | null; pieces: number; lines: number; order: Uint32Array; starts: Uint32Array | null; points: Float32Array; at: number };
  const draft = (tool: number | null): Draft => ({ tool, pieces: 0, lines: 0, order: new Uint32Array(0), starts: null, points: new Float32Array(0), at: 0 });
  const air = draft(null);
  const cuts = new Map<number, Draft>();
  // Moves by one tool follow each other: it is looked up when it changes.
  let last: Draft | undefined;
  const setOf = (i: number): Draft => {
    if (path[i + 6] === 1) return air;
    const tool = path[i + 7];
    if (last?.tool === tool) return last;
    last = cuts.get(tool);
    if (!last) cuts.set(tool, (last = draft(tool)));
    return last;
  };
  const skips = without.size > 0;
  const span = (k: number) => (turned ? chordsOf(turned[k * 2 + 1] - turned[k * 2], bend) : 1);

  for (let k = 0; k < count; k++) {
    const set = skips && without.has(k) ? null : setOf(k * PIECE);
    if (set) {
      set.pieces++;
      set.lines += span(k);
    }
    if (!turned) continue;
    const from = turnsFrom(turned, k);
    if (from === turned[k * 2]) continue;
    if (set !== air) air.pieces++;
    air.lines += chordsOf(turned[k * 2] - from, bend);
  }

  const sets = [...cuts.values(), air];
  for (const set of sets) {
    set.order = new Uint32Array(set.pieces);
    if (wind) set.starts = new Uint32Array(set.pieces + 1);
    set.points = new Float32Array(set.lines * 6);
    set.pieces = 0;
  }
  const begin = (set: Draft, k: number) => {
    if (set.starts) set.starts[set.pieces] = set.at / 6;
    set.order[set.pieces++] = k;
  };
  for (let k = 0; k < count; k++) {
    const i = k * PIECE;
    const set = skips && without.has(k) ? null : setOf(i);
    if (set) begin(set, k);
    if (!wind || !turned) {
      if (set) set.at = flatLine(set.points, set.at, path, i, ceiling);
      continue;
    }
    const to = turned[k * 2];
    const from = turnsFrom(turned, k);
    if (from !== to) {
      if (set !== air) begin(air, k);
      air.at = windLines(air.points, air.at, wind, path, ceiling, i, i, from, to, chordsOf(to - from, bend));
    }
    if (set) set.at = windLines(set.points, set.at, wind, path, ceiling, i, i + 3, to, turned[k * 2 + 1], span(k));
  }
  for (const set of sets) if (set.starts) set.starts[set.pieces] = set.at / 6;
  return sets.map(({ tool, order, starts, points }) => ({ tool, order, starts, points }));
}

/** How many lines of a set are drawn while the first `moves` moves of the file are shown: found by halving, however long the file. */
export function linesShown({ order, starts }: Pick<PathSet, "order" | "starts">, moves: number): number {
  let low = 0;
  let high = order.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (order[middle] < moves) low = middle + 1;
    else high = middle;
  }
  return starts ? starts[low] : low;
}
