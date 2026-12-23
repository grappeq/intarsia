// The geometry of the side view under the drawing: a cut across the stock along one line, and what it shows there. Which member it
// goes through and where, where it enters and leaves each area (an island or a hole inside an area leaves a gap), the wood as it
// stands, the part's floors, what the step cuts, how a dragged end snaps, and the words on the bit's reach. Free of the window and
// the core, so that it can be tested. Lengths are mm, the drawing's own (Y up); depths are mm below the stock's surface.

import type { Design, Ring, ShapeCut, Side, StepWood, Tool } from "../core/types";
import { fmt, grooveWidth } from "../state/model";
import { toThousandths, type Member } from "./depths";
import { levelsOf } from "./levels";
import { PAGE_LIE, sizeLying } from "./lie";
import { faceOfShape } from "./shapeFaces";

export type Pt = [number, number];

/** The straight line the side view cuts along, from its left end to its right, and how long it is. */
export interface Line {
  from: Pt;
  to: Pt;
  length: number;
}

/** An area: its outer ring and the holes in it, which an island lying in a hole puts back by being an area of its own. */
export interface Rings {
  outer: Ring;
  holes: Ring[];
}

/** A stretch of the line, `t0` to `t1` mm from its left end. */
export interface Span {
  t0: number;
  t1: number;
}

/** The first of the picked group is cut through; with nothing picked, the first row. Null where there is none. */
export function cutMember<T extends Member>(picked: readonly T[], rows: readonly T[]): T | null {
  return picked[0] ?? rows[0] ?? null;
}

/** The rings of a shape, or of a level of a part's outline, as they lie in the stock. Null for a shape or level the drawing has not. */
export function ringsOf(design: Design | null | undefined, member: Member): Rings | null {
  const region = design?.regions.find((r) => r.id === member.shape);
  if (!region || region.open) return null;
  if (member.key === undefined) return { outer: region.outer, holes: region.holes };
  const area = levelsOf(region).find((a) => a.key === member.key);
  return area ? { outer: area.outer, holes: area.holes ?? [] } : null;
}

/** Where the line is inside the area: each stretch between a crossing into it and the next out, the holes left out (even and odd crossings). */
export function insideSpans(line: Line, area: Rings): Span[] {
  if (!(line.length > 0)) return [];
  const [ux, uy] = [(line.to[0] - line.from[0]) / line.length, (line.to[1] - line.from[1]) / line.length];
  const crossings: number[] = [];
  for (const ring of [area.outer, ...area.holes]) {
    const side = (p: Pt) => ux * (p[1] - line.from[1]) - uy * (p[0] - line.from[0]);
    for (let i = 0; i < ring.length; i++) {
      const [a, b] = [ring[i], ring[(i + 1) % ring.length]];
      const [da, db] = [side(a), side(b)];
      // A vertex on the line counts as being on one side only, so that it is crossed once and an edge along the line not at all.
      if (da > 0 === db > 0) continue;
      const s = da / (da - db);
      crossings.push(ux * (a[0] + s * (b[0] - a[0]) - line.from[0]) + uy * (a[1] + s * (b[1] - a[1]) - line.from[1]));
    }
  }
  crossings.sort((p, q) => p - q);
  const spans: Span[] = [];
  for (let i = 0; i + 1 < crossings.length; i += 2) {
    const [t0, t1] = [Math.max(0, crossings[i]), Math.min(line.length, crossings[i + 1])];
    if (t1 - t0 > 1e-6) spans.push({ t0, t1 });
  }
  return spans;
}

/** The stretches of the line that lie in both lists, each in order and none over another. */
function bothSpans(a: readonly Span[], b: readonly Span[]): Span[] {
  return a.flatMap((p) => b.map((q) => ({ t0: Math.max(p.t0, q.t0), t1: Math.min(p.t1, q.t1) }))).filter((s) => s.t1 - s.t0 > 1e-6);
}

/** Where the line is no further than `reach` from the stretch `a` to `b` of an outline: one stretch, or none. */
function nearEdge(line: Line, a: Pt, b: Pt, reach: number): Span | null {
  const [ux, uy] = [(line.to[0] - line.from[0]) / line.length, (line.to[1] - line.from[1]) / line.length];
  // Each end as it lies from the line: how far along it, and how far beside.
  const of = (p: Pt): Pt => [ux * (p[0] - line.from[0]) + uy * (p[1] - line.from[1]), ux * (p[1] - line.from[1]) - uy * (p[0] - line.from[0])];
  const [[at, as], [bt, bs]] = [of(a), of(b)];
  let [t0, t1] = [Infinity, -Infinity];
  const add = (t: number) => {
    t0 = Math.min(t0, t);
    t1 = Math.max(t1, t);
  };
  // Round each end.
  for (const [t, s] of [[at, as], [bt, bs]] as Pt[]) {
    if (Math.abs(s) > reach) continue;
    const half = Math.sqrt(reach * reach - s * s);
    add(t - half);
    add(t + half);
  }
  // Along each side of it: where the line crosses the edge moved out by `reach`.
  const length = Math.hypot(bt - at, bs - as);
  if (length > 1e-9) {
    for (const way of [-1, 1]) {
      const [nt, ns] = [(-way * reach * (bs - as)) / length, (way * reach * (bt - at)) / length];
      const [s0, s1] = [as + ns, bs + ns];
      if (s0 > 0 === s1 > 0) continue;
      add(at + nt + (s0 / (s0 - s1)) * (bt - at));
    }
  }
  return t1 - t0 > 1e-6 ? { t0, t1 } : null;
}

/**
 * Where the line is in the strip that a tool `wide` mm wide cuts as it runs along the outlines of the area: on their outside, on
 * their inside, or with half its width on each side.
 */
export function stripSpans(line: Line, area: Rings, side: Side, wide: number): Span[] {
  if (!(line.length > 0) || !(wide > 0)) return [];
  const near: Span[] = [];
  for (const ring of [area.outer, ...area.holes]) for (let i = 0; i < ring.length; i++) {
    const found = nearEdge(line, ring[i], ring[(i + 1) % ring.length], side === "on" ? wide / 2 : wide);
    if (found) near.push({ t0: Math.max(0, found.t0), t1: Math.min(line.length, found.t1) });
  }
  const joined: Span[] = [];
  for (const s of near.filter((one) => one.t1 > one.t0).sort((p, q) => p.t0 - q.t0)) {
    const last = joined[joined.length - 1];
    if (last && s.t0 <= last.t1 + 1e-6) last.t1 = Math.max(last.t1, s.t1);
    else joined.push({ ...s });
  }
  if (side === "on") return joined;
  const inside = insideSpans(line, area);
  if (side === "inside") return bothSpans(joined, inside);
  const ends = [0, ...inside.flatMap((s) => [s.t0, s.t1]), line.length];
  const outside: Span[] = [];
  for (let i = 0; i + 1 < ends.length; i += 2) outside.push({ t0: ends[i], t1: ends[i + 1] });
  return bothSpans(joined, outside);
}

const total = (spans: readonly Span[]) => spans.reduce((sum, s) => sum + s.t1 - s.t0, 0);

/** Where along the area's box the line is tried, as fractions of it: the middle first. */
const TRIES = [0.5, 0.4, 0.6, 0.3, 0.7, 0.2, 0.8, 0.1, 0.9];

/**
 * The line that cuts through an area across its narrow side, over the whole stock `width` × `height`: along Y where the box is
 * wider than it is tall, along X where it is not. The middle of the box when the line there passes well through the area; else the
 * nearest to it that does, for the middle may lie on an island, or outside an L. Left to right is from the top of the drawing down,
 * and from its left to its right. Null where no line passes through it.
 */
export function chooseLine(area: Rings, stock: { width: number; height: number }): Line | null {
  const xs = area.outer.map((p) => p[0]);
  const ys = area.outer.map((p) => p[1]);
  if (xs.length < 3) return null;
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const along = x1 - x0 >= y1 - y0 ? "y" : "x";
  const at = (fraction: number): Line =>
    along === "y"
      ? { from: [x0 + (x1 - x0) * fraction, stock.height], to: [x0 + (x1 - x0) * fraction, 0], length: stock.height }
      : { from: [0, y0 + (y1 - y0) * fraction], to: [stock.width, y0 + (y1 - y0) * fraction], length: stock.width };
  const tried = TRIES.map((f) => at(f)).map((line) => ({ line, inside: total(insideSpans(line, area)) }));
  const best = Math.max(...tried.map((t) => t.inside));
  if (!(best > 1e-6)) return null;
  return tried.find((t) => t.inside >= best / 2)!.line;
}

/**
 * The line for the member the side view cuts through, or null where it has no area. `stock` is the drawing's width and height and
 * `thickness` the material's, all as it first lay; the line runs across the page the member's shape is kept on, which for a shape of an
 * edge is the material stood on that edge.
 */
export function lineFor(design: Design | null | undefined, member: Member | null, stock: { width: number; height: number }, thickness: number): Line | null {
  const rings = member && ringsOf(design, member);
  if (!rings) return null;
  const face = faceOfShape(design!.regions.find((r) => r.id === member.shape)!.feature);
  // A shape of a direction lies on no face's page: no line across it.
  if (face === null) return null;
  const [width, height] = sizeLying(PAGE_LIE[face], [stock.width, stock.height, thickness]);
  return chooseLine(rings, { width, height });
}

/** The two points of a line, for the core to be asked of: the same numbers `stepWood` is given, the drawing's own. */
export const pointsOf = (line: Line): [Pt, Pt] => [line.from, line.to];

/** A key for the line, to tell one the core has answered from another. */
export const lineKey = (line: Line | null): string => (line ? `${line.from.map((v) => toThousandths(v)).join(",")}>${line.to.map((v) => toThousandths(v)).join(",")}` : "");

/** A stretch of what the step cuts: from `from` down to `to` over `t0` to `t1`, by the member it is of. */
export interface Band extends Span {
  from: number;
  to: number;
  member: string;
  label: string;
  picked: boolean;
}

/** What one member of the step cuts, as it lies along the line: at what depths, and whether it is the picked group's. */
export interface CutMember extends Member {
  label: string;
  start: number;
  end: number;
  nothing?: string;
  /** The core's cut of it, for the side a contour runs on. */
  cut?: Pick<ShapeCut, "side">;
}

/** Of a contour, what it cuts round its shapes: a strip as wide as its tool, on the side the step runs on where a shape has none of its own. */
export interface Strip {
  wide: number;
  side: Side;
}

/** How wide a contour's strip is drawn until its tool is chosen, mm. */
const STRIP_UNKNOWN = 3;

/** How wide the strip is that `tool` cuts at the surface of a cut `deep` mm deep: an end mill its own width, a V-bit as wide as its cone is there, a ball end mill as wide as its ball is there (`grooveWidth`). */
export function stripWide(tool: Pick<Tool, "kind" | "diameter" | "tipDiameter" | "tipAngle"> | undefined, deep: number): number {
  if (!tool || !(tool.diameter > 0)) return STRIP_UNKNOWN;
  if (tool.kind === "ball_end") return grooveWidth(tool, deep);
  if (tool.kind !== "v_bit" || !tool.tipAngle) return tool.diameter;
  return Math.min(tool.diameter, (tool.tipDiameter ?? 0) + 2 * Math.max(0, deep) * Math.tan((tool.tipAngle * Math.PI) / 360));
}

const same = (a: Member, b: Member) => a.shape === b.shape && a.key === b.key;
const idOf = (m: Member) => (m.key === undefined ? String(m.shape) : `${m.shape}/${m.key}`);

/**
 * The profile of what the step cuts: one band for each stretch of each member that has something to cut, from its start down to its
 * end, never past `thickness`. A level's area holds the deeper levels inside it, so the outer's band runs on each side of an inner
 * one, and the inner's lies from the outer's floor down. The picked group's are marked. Of a contour, the `strip` its tool cuts along
 * each outline, and not what lies within: of the part's own outline along its rim alone, as the holes in it are shapes of their own.
 */
export function bandsOf(line: Line, design: Design | null | undefined, members: readonly CutMember[], picked: readonly Member[], thickness: number, strip: Strip | null = null): Band[] {
  const out: Band[] = [];
  for (const m of members) {
    const rings = ringsOf(design, m);
    const to = Math.min(m.end, thickness);
    if (!rings || m.nothing !== undefined || !(to > m.start + 1e-6)) continue;
    const rim = design?.regions.find((r) => r.id === m.shape)?.feature?.kind === "outline" ? { outer: rings.outer, holes: [] } : rings;
    const spans = strip ? stripSpans(line, rim, m.cut?.side ?? strip.side, strip.wide) : insideSpans(line, rings);
    for (const s of spans) out.push({ ...s, from: m.start, to, member: idOf(m), label: m.label, picked: picked.some((p) => same(p, m)) });
  }
  return out;
}

/** A floor of the part along the line: `depth` mm below the surface over `t0` to `t1`. */
export interface Floor extends Span {
  depth: number;
}

/** An area of the part and where its floor is, mm below the surface. */
export interface FloorArea {
  rings: Rings;
  depth: number;
}

/** The part's floors under what the step cuts: each shape's own, and every level of each outline a member is of, floor below the surface = `thickness` less its height. */
export function floorAreas(design: Design | null | undefined, members: readonly Member[], thickness: number): FloorArea[] {
  const out: FloorArea[] = [];
  const seen = new Set<string>();
  const add = (key: string, rings: Rings, floor: number) => {
    if (seen.has(key)) return;
    seen.add(key);
    out.push({ rings, depth: Math.max(0, Math.min(thickness, toThousandths(thickness - floor))) });
  };
  for (const m of members) {
    const region = design?.regions.find((r) => r.id === m.shape);
    const feature = region?.feature;
    if (!region || !feature || feature.lost || region.open) continue;
    const levels = levelsOf(region);
    if (levels.length > 0) for (const a of levels) add(`${m.shape}/${a.key}`, { outer: a.outer, holes: a.holes ?? [] }, a.floor);
    else add(String(m.shape), { outer: region.outer, holes: region.holes }, feature.floor);
  }
  return out;
}

/** The part's floor along the line: where several areas lie over each other (a level holds the deeper ones), the deepest floor. Gaps where the part has no floor. */
export function floorsOf(line: Line, areas: readonly FloorArea[]): Floor[] {
  const found = areas.map((a) => ({ spans: insideSpans(line, a.rings), depth: a.depth }));
  const marks = [...new Set(found.flatMap((f) => f.spans.flatMap((s) => [s.t0, s.t1])))].sort((p, q) => p - q);
  const out: Floor[] = [];
  for (let i = 0; i + 1 < marks.length; i++) {
    const mid = (marks[i] + marks[i + 1]) / 2;
    const depths = found.filter((f) => f.spans.some((s) => s.t0 <= mid && mid <= s.t1)).map((f) => f.depth);
    if (depths.length === 0) continue;
    const depth = Math.max(...depths);
    const last = out[out.length - 1];
    if (last && Math.abs(last.t1 - marks[i]) < 1e-9 && Math.abs(last.depth - depth) < 1e-9) last.t1 = marks[i + 1];
    else out.push({ t0: marks[i], t1: marks[i + 1], depth });
  }
  return out;
}

/** The wood as it stands before the step along the line: its top's depth over each stretch, equal neighbours joined. Null where the core did not say, and the surface is all that is known. */
export function woodAlong(answer: StepWood["line"] | undefined, length: number): Floor[] | null {
  const wood = answer?.wood;
  if (!wood || wood.length === 0 || !wood.every((d) => Number.isFinite(d))) return null;
  const n = wood.length;
  const h = n > 1 ? length / (n - 1) : length;
  const out: Floor[] = [];
  wood.forEach((depth, i) => {
    const [t0, t1] = [Math.max(0, n > 1 ? (i - 0.5) * h : 0), Math.min(length, n > 1 ? (i + 0.5) * h : length)];
    const last = out[out.length - 1];
    if (last && Math.abs(last.depth - depth) < 1e-9) last.t1 = t1;
    else out.push({ t0, t1, depth });
  });
  return out;
}

/** How far a dragged end moves at a time, mm, and how near a depth that matters it holds on to. */
export const DRAG_STEP = 0.25;
export const HOLD_WITHIN = 0.45;

/** `raw` depth rounded to the step, and held on to the nearest of `holds` within reach: the wood's top, the part's floor, as far as the bit reaches. */
export function snapDepth(raw: number, holds: readonly number[]): number {
  const stepped = Math.round(raw / DRAG_STEP) * DRAG_STEP;
  let best = stepped;
  let near = HOLD_WITHIN;
  for (const hold of holds) {
    if (!Number.isFinite(hold)) continue;
    const gap = Math.abs(stepped - hold);
    if (gap < near) [best, near] = [hold, gap];
  }
  return toThousandths(best);
}

/** The most a start may be dragged or nudged to and the least an end: a step from the other. */
export function dragLimits(end: "start" | "depth", start: number, to: number, thickness: number): { min: number; max: number } {
  return end === "start" ? { min: 0, max: Math.max(0, Math.min(to, thickness) - DRAG_STEP) } : { min: Math.min(start + DRAG_STEP, thickness), max: thickness };
}

/** What a dragged end is, from where the pointer is: `raw` mm below the surface, snapped and kept within its limits. */
export function draggedTo(end: "start" | "depth", raw: number, held: { start: number; end: number; holds: readonly number[] }, thickness: number): number {
  const { min, max } = dragLimits(end, held.start, held.end, thickness);
  return toThousandths(Math.min(max, Math.max(min, snapDepth(raw, held.holds))));
}

/** What an arrow key does to an end: a step up or down (`dir` -1 or 1), ten steps with Shift, to the limits; Home and End go to them. */
export function nudgedTo(end: "start" | "depth", value: number, dir: -1 | 1, big: boolean, held: { start: number; end: number }, thickness: number): number {
  const { min, max } = dragLimits(end, held.start, held.end, thickness);
  const moved = Math.round((value + dir * DRAG_STEP * (big ? 10 : 1)) / DRAG_STEP) * DRAG_STEP;
  return toThousandths(Math.min(max, Math.max(min, moved)));
}

const n = (value: number) => fmt(toThousandths(value));

/** The line of words on the bit's reach: how much wood stands beside the bit at the end of the cut, and how much cutting edge it has. Null where either is not known: nothing is said of the reach then. */
export function reachWords(end: number, reachFrom: number | null | undefined, edge: number | null | undefined): { text: string; ok: boolean } | null {
  if (reachFrom === null || reachFrom === undefined || !Number.isFinite(reachFrom) || edge === null || edge === undefined || !(edge > 0)) return null;
  const need = Math.max(0, end - reachFrom);
  const ok = need <= edge + 0.005;
  return { text: `${n(need)} mm of material beside the bit, ${n(edge)} mm of cutting edge: ${ok ? "reaches" : "too short"}`, ok };
}

/** The drawing's marks for a group: whether a shape or level is among the picked, for the drawing to light it. */
export const memberPicked = (picked: readonly Member[], shape: number, key?: string): boolean => picked.some((m) => m.shape === shape && m.key === key);

/** A small mark in the drawing: the letter of a level, where it lies, mm, in the drawing's own (Y up), and whether it is the picked group's. */
export interface Mark {
  id: string;
  text: string;
  x: number;
  y: number;
  picked: boolean;
}

const thin = (ring: Ring): Ring => (ring.length <= 160 ? ring : ring.filter((_, i) => i % Math.ceil(ring.length / 160) === 0));

/** Whether the point is in the ring: even and odd. */
function within(ring: Ring, [x, y]: Pt): boolean {
  let on = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [a, b] = [ring[i], ring[j]];
    if (a[1] > y !== b[1] > y && x < ((b[0] - a[0]) * (y - a[1])) / (b[1] - a[1]) + a[0]) on = !on;
  }
  return on;
}

/** How far the point is from the nearest edge of the ring. */
function fromRing(ring: Ring, [x, y]: Pt): number {
  let least = Infinity;
  for (let i = 0; i < ring.length; i++) {
    const [a, b] = [ring[i], ring[(i + 1) % ring.length]];
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const len = dx * dx + dy * dy;
    const t = len > 0 ? Math.max(0, Math.min(1, ((x - a[0]) * dx + (y - a[1]) * dy) / len)) : 0;
    least = Math.min(least, Math.hypot(x - (a[0] + t * dx), y - (a[1] + t * dy)));
  }
  return least;
}

/** Whether the point lies in the area: in its outer ring and in none of its holes. */
const inArea = (area: Rings, p: Pt): boolean => within(area.outer, p) && !area.holes.some((h) => within(h, p));

/**
 * The point of `mine` that lies in no one of `others` (each an area, with its holes: an island standing in a deeper level is not that
 * level's), at least `apart` from each of `taken`, and farthest from every edge: found on a grid, then on finer ones round the best.
 * Null where there is none.
 */
export function freePoint(mine: Rings, others: readonly Rings[], taken: readonly Pt[], apart: number): { x: number; y: number; room: number } | null {
  const [m, rest] = [{ outer: thin(mine.outer), holes: mine.holes.map(thin) }, others.map((o) => ({ outer: thin(o.outer), holes: o.holes.map(thin) }))];
  const rings = [m.outer, ...m.holes, ...rest.flatMap((o) => [o.outer, ...o.holes])];
  const room = (p: Pt): number => {
    if (!inArea(m, p) || rest.some((o) => inArea(o, p)) || taken.some((t) => Math.hypot(t[0] - p[0], t[1] - p[1]) < apart)) return -Infinity;
    return Math.min(...rings.map((r) => fromRing(r, p)));
  };
  const xs = m.outer.map((p) => p[0]);
  const ys = m.outer.map((p) => p[1]);
  let [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  let best: { x: number; y: number; room: number } = { x: (x0 + x1) / 2, y: (y0 + y1) / 2, room: -Infinity };
  for (let pass = 0; pass < 3; pass++) {
    const n = 24;
    for (let i = 0; i <= n; i++)
      for (let j = 0; j <= n; j++) {
        const [x, y] = [x0 + ((x1 - x0) * i) / n, y0 + ((y1 - y0) * j) / n];
        const r = room([x, y]);
        if (r > best.room) best = { x, y, room: r };
      }
    if (!(best.room > 0)) return null;
    const [w, h] = [(x1 - x0) / 6, (y1 - y0) / 6];
    [x0, x1, y0, y1] = [best.x - w, best.x + w, best.y - h, best.y + h];
  }
  return best.room > 0 ? best : null;
}

/** Half the width of a level's mark, in what `pixel` is a pixel of: round for a letter, longer for "Top" or "13G". */
export const markHalf = (text: string, pixel: number): number => Math.max(8.5, 3.6 * text.length + 4) * pixel;

/**
 * The letters of the levels the step cuts, each at a point of its own area that no other level takes (a level's area holds the
 * deeper ones, also one that runs on past its edge, and an island in a deeper level is not that level's), and a mark's width
 * off every mark before it and every point of `avoid`, where `radius` mm is a mark's. A level with no such room has none. Shapes
 * carry their ids already, as the number tags.
 */
export function levelMarks(
  design: Design | null | undefined,
  members: readonly { shape: number; key?: string; label: string }[],
  picked: readonly Member[],
  radius = 1,
  avoid: readonly { x: number; y: number }[] = [],
): Mark[] {
  const out: Mark[] = [];
  const taken: Pt[] = avoid.map((p) => [p.x, p.y]);
  for (const m of members) {
    if (m.key === undefined) continue;
    const levels = levelsOf(design?.regions.find((r) => r.id === m.shape));
    const mine = levels.find((a) => a.key === m.key);
    if (!mine) continue;
    const others = levels.filter((a) => a !== mine && a.floor <= mine.floor).map((a) => ({ outer: a.outer, holes: a.holes ?? [] }));
    const spot = freePoint({ outer: mine.outer, holes: mine.holes ?? [] }, others, taken, radius + markHalf(m.label, radius / 8.5));
    if (!spot) continue;
    taken.push([spot.x, spot.y]);
    out.push({ id: `${m.shape}/${m.key}`, text: m.label, x: spot.x, y: spot.y, picked: memberPicked(picked, m.shape, m.key) });
  }
  return out;
}

/** How the picture is laid out in `width` px: the gutter for the depths on the left, and how many px to the mm along the line and down, `length` mm long. */
export function scaleFor(width: number, length: number): { gutter: number; right: number; k: number } {
  // On a narrow screen the two grips for From and To stand in the margin on the right, beside the wood and not over it.
  const [gutter, right] = [46, width < 640 ? 92 : 12];
  const k = length > 0 ? Math.max(0.5, Math.min(7, (width - gutter - right) / length)) : 1;
  return { gutter, right, k };
}

/** A letter or id over a cut of the side view: whose, and where along the line. */
export interface BandLabel {
  member: string;
  text: string;
  t: number;
  picked: boolean;
}

/**
 * The letter of each member the line cuts, over its widest stretch that no deeper member covers: an outer area's letter stands over
 * what is left of it on one side of an inner one, and the inner has its own. A member whose widest such stretch is shorter than
 * `minLength` mm, what its letter needs, has none.
 */
export function bandLabels(bands: readonly Band[], minLength: number): BandLabel[] {
  const out: BandLabel[] = [];
  const members = [...new Set(bands.map((b) => b.member))];
  for (const id of members) {
    const mine = bands.filter((b) => b.member === id);
    const deeper = bands.filter((b) => b.member !== id && b.to > mine[0].to + 1e-6);
    let best: Span | null = null;
    for (const b of mine) {
      let pieces: Span[] = [{ t0: b.t0, t1: b.t1 }];
      for (const d of deeper) pieces = pieces.flatMap((p) => (d.t1 <= p.t0 || d.t0 >= p.t1 ? [p] : [{ t0: p.t0, t1: Math.min(p.t1, d.t0) }, { t0: Math.max(p.t0, d.t1), t1: p.t1 }]));
      for (const p of pieces) if (p.t1 - p.t0 > (best ? best.t1 - best.t0 : 0)) best = p;
    }
    if (best && best.t1 - best.t0 >= minLength) out.push({ member: id, text: mine[0].label, t: (best.t0 + best.t1) / 2, picked: mine.some((b) => b.picked) });
  }
  return out;
}

/** How far the pointer has to move, px, before a press on a line is a drag: a click alone changes nothing. */
export const DRAG_FROM = 3;

/** What a press on a line holds on to: how far the pointer is from the line's true place, px, kept through the drag so that the line does not jump to it. */
export const grabOffset = (lineY: number, pointerY: number): number => lineY - pointerY;

/** Whether the pointer has moved far enough from where it went down for the press to be a drag. */
export const dragBegun = (downY: number, pointerY: number): boolean => Math.abs(pointerY - downY) >= DRAG_FROM;

/** The depth the pointer asks of a dragged line: `pointerY` and `top` of the picture on the screen, `air` the picture's px above the surface, `k` px to the mm, `offset` the grab's. */
export const depthAtPointer = (pointerY: number, offset: number, pictureTop: number, air: number, k: number): number => (pointerY + offset - pictureTop - air) / k;

/**
 * The depths each end holds on to as it is dragged: the From, to the wood's top and the part's start; the To, to the part's floor and
 * as far as the bit reaches. Those not known are left out.
 */
export function holdsOf(end: "start" | "depth", known: { woodTop: number | null; ownStart: number; ownEnd: number | null; reachFrom: number | null; edge: number | null | undefined }): number[] {
  const list = end === "start" ? [known.woodTop, known.ownStart] : [known.ownEnd, known.reachFrom !== null && known.edge ? known.reachFrom + known.edge : null];
  return list.filter((h): h is number => h !== null && Number.isFinite(h));
}

/** The picture's least height, px, that a line can be dragged in on a phone. */
export const LEAST_HEIGHT = 160;

/**
 * Where the pills of the two lines stand, as how far each is moved from its line, px: where the lines are nearer than `gap`, the From's
 * is moved up and the To's down so that neither covers the other, the lines themselves staying at their true places.
 */
export function pillShifts(yStart: number, yEnd: number, gap: number): { start: number; depth: number } {
  const near = gap - (yEnd - yStart);
  if (near <= 0) return { start: 0, depth: 0 };
  return { start: -near / 2, depth: near / 2 };
}
