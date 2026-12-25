// The sums of the Scale mode: the handles a selection has and where they lie, what a drag of one or a typed number makes of the
// size, and the percentage of the starting size. Sizes and places are the stock's millimetres, Y up. Free of the window.

import type { Rect } from "./rect";
import type { Spot } from "./turnAngles";
import type { V3 } from "./turnRings";

/** The handle of the width, of the height, or of both: the one handle while the proportions are kept, the corner while not. */
export type HandleId = "x" | "y" | "both";

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type Pair = readonly [number, number];

/** A side shorter than this is no side: a straight line has no width or no height, and none is divided by. */
export const FLAT = 1e-6;
/** The smallest a side that has a size is made, mm. */
export const LEAST = 0.5;

export const has = (side: number): boolean => side > FLAT;
export const round2 = (v: number): number => Math.round(v * 100) / 100 + 0;

/** The corner the handles are at: away from the reference point; where that is in a middle row or column, right and top. */
export const farOf = (anchor: Pair): [number, number] => [anchor[0] === 1 ? 0 : 1, anchor[1] === 1 ? 0 : 1];

export function handlesOf([width, height]: Pair, linked: boolean): HandleId[] {
  if (!has(width) && !has(height)) return [];
  if (linked) return ["both"];
  if (has(width) && has(height)) return ["both", "x", "y"];
  return [has(width) ? "x" : "y"];
}

/** The smallest factor of a side `now` mm long, `base` mm at the start: down to half a millimetre, or to what it was already. */
export const floorFactor = (now: number, base: number): number => (has(now) ? Math.min(LEAST, now, has(base) ? base : now) / now : 0);

/** The percentage the size is of the starting size; null where width and height were scaled apart. */
export function percentOf(size: Pair, base: Pair): number | null {
  const [a, b] = [0, 1].map((i) => (has(base[i]) && has(size[i]) ? (size[i] / base[i]) * 100 : null));
  if (a !== null && b !== null) return Math.abs(a - b) < 0.06 ? round2(a) : null;
  const one = a ?? b;
  return one === null ? null : round2(one);
}

/** What a typed number is of. */
export type Field = "w" | "h" | "percent";

/** The factors a typed number stretches by; null for no change. */
export function typedFactors(field: Field, value: number, size: Pair, base: Pair, linked: boolean): [number, number] | null {
  if (!Number.isFinite(value) || value <= 0) return null;
  const floors = [floorFactor(size[0], base[0]), floorFactor(size[1], base[1])];
  let f: number[];
  if (field === "percent") {
    if (round2(value) === percentOf(size, base)) return null;
    f = [0, 1].map((i) => (has(size[i]) && has(base[i]) ? (base[i] * value) / 100 / size[i] : 1));
    // Both sides stay at one percentage where the least size holds one of them.
    const up = Math.max(1, ...[0, 1].map((i) => floors[i] / f[i]));
    f = f.map((q, i) => (has(size[i]) ? q * up : 1));
  } else {
    const i = field === "w" ? 0 : 1;
    if (!has(size[i]) || round2(size[i]) === round2(value)) return null;
    const to = value / size[i];
    if (linked) {
      const kept = Math.max(to, ...floors);
      f = [kept, kept];
    } else {
      f = [1, 1];
      f[i] = Math.max(to, floors[i]);
    }
  }
  return Math.abs(f[0] - 1) < 1e-12 && Math.abs(f[1] - 1) < 1e-12 ? null : [f[0], f[1]];
}

/**
 * A number `now` dragged to `v`: whole steps, caught at every half of `whole` when within 2.5 % of it. Shift: steps of 10. Ctrl: free.
 * Dragged by less than half a step it stays as it is, and a step never takes it the other way than the drag: a side shorter than
 * a step does not grow where it is dragged smaller.
 */
export function step(v: number, now: number, whole: number, keys: { shift?: boolean; ctrl?: boolean }): number {
  if (keys.ctrl) return v;
  const unit = keys.shift ? 10 : 1;
  if (Math.abs(v - now) < unit / 2) return now;
  const caught = (Math.round((v / whole) * 2) / 2) * whole;
  const to = !keys.shift && caught > 0 && Math.abs(v - caught) <= whole * 0.025 ? caught : Math.max(unit, Math.round(v / unit) * unit);
  return v < now ? Math.min(to, now) : Math.max(to, now);
}

const minus = (v: number) => String(round2(v)).replace("-", "−");
const signed = (v: number) => (round2(v) > 0 ? "+" : "") + minus(v);

export interface Stretch {
  fx: number;
  fy: number;
  label: string;
}

export interface DragOf {
  id: HandleId;
  linked: boolean;
  /** The size as the drag began, and the starting size the percentages count from. */
  size: Pair;
  base: Pair;
  anchor: Pair;
  /** The least and the most percentage, where there are any: a part's. In place of the least side. */
  limits?: Pair;
}

/**
 * What a handle dragged by `by` mm stretches by. The far corner goes with the pointer, wherever the handle had to be put. `by` null
 * is a drag that is where it began, which changes nothing.
 */
export function dragged({ id, linked, size, base, anchor, limits }: DragOf, by: Pair | null, keys: { shift?: boolean; ctrl?: boolean }): Stretch {
  const far = farOf(anchor);
  const arm = [0, 1].map((i) => (has(size[i]) ? (far[i] - anchor[i]) * size[i] : 0));
  if (linked) {
    const side = has(size[0]) ? 0 : 1;
    const now = has(base[side]) ? (size[side] / base[side]) * 100 : 100;
    if (!by) return { fx: 1, fy: 1, label: `${minus(now)}%` };
    const raw = 1 + (by[0] * arm[0] + by[1] * arm[1]) / (arm[0] ** 2 + arm[1] ** 2);
    const to = step(Math.max(0.1, raw * now), now, 100, keys);
    const f = limits ? Math.min(limits[1], Math.max(limits[0], to)) / now : Math.max(floorFactor(size[0], base[0]), floorFactor(size[1], base[1]), to / now);
    return { fx: f, fy: f, label: `${minus(f * now)}%` };
  }
  const axes = (id === "x" ? [0] : id === "y" ? [1] : [0, 1]).filter((i) => has(size[i]));
  const f = [1, 1];
  if (by)
    for (const i of axes) {
      const raw = Math.max(0.01, size[i] * (1 + by[i] / arm[i]));
      f[i] = Math.max(floorFactor(size[i], base[i]), step(raw, size[i], has(base[i]) ? base[i] : size[i], keys) / size[i]);
    }
  return { fx: f[0], fy: f[1], label: `${axes.map((i) => signed(size[i] * (f[i] - 1))).join(" × ")} mm` };
}

/** The box stretched by the factors about the point `anchor` of it, counted from its left and bottom. */
export const stretchedBox = (box: Box, anchor: Pair, fx: number, fy: number): Box => ({
  x: box.x + anchor[0] * box.width * (1 - fx),
  y: box.y + anchor[1] * box.height * (1 - fy),
  width: box.width * fx,
  height: box.height * fy,
});

/**
 * Where a point of a part lies once the part is `f` times as large about `pivot`, as the core places it: one that stands on the
 * stock's bottom stands on it still, and none goes below it. `lift` is how far its bottom was off the stock's.
 */
export function grownAbout([x, y, z]: V3, pivot: V3, f: number, lift: number): V3 {
  const bottom = lift <= FLAT ? lift : Math.max(0, pivot[2] + (lift - pivot[2]) * f);
  return [pivot[0] + (x - pivot[0]) * f, pivot[1] + (y - pivot[1]) * f, bottom + (z - lift) * f];
}

/** How far outside the frame a handle's middle lies, and how near two of them may come, in pixels of the screen. */
const OUT = 17;
const APART = 22;

/** Where a handle lies, told by the frame so that it goes with the frame as it is dragged. */
export interface Place {
  /** The point of the frame it is by, as fractions of the box from its left and bottom. */
  u: number;
  v: number;
  /** The way from that point out of the frame, on the stock. */
  out: Pair;
  /** How far along that way, in pixels of the screen; less than 0 is inside the frame. */
  off: number;
  /** A further move on the view, where nowhere by the frame was to be had. */
  shift: Pair;
}

/** Where a view sees a point of the stock's top. */
export type ToView = (x: number, y: number) => Spot;

/** A place on the view; `unit` is how much of the view's measure one pixel of the screen is. */
export function spotOf(box: Box, place: Place, toView: ToView, unit: number): Spot {
  const [x, y] = [box.x + place.u * box.width, box.y + place.v * box.height];
  const at = toView(x, y);
  const on = toView(x + place.out[0], y + place.out[1]);
  const long = Math.hypot(on[0] - at[0], on[1] - at[1]);
  const k = long > 0 ? (place.off * unit) / long : 0;
  return [at[0] + (on[0] - at[0]) * k + place.shift[0], at[1] + (on[1] - at[1]) * k + place.shift[1]];
}

/** The places a handle can take, the best first: outside its own place, along its side, then in towards the reference point. */
function candidates(id: HandleId, anchor: Pair, size: Pair): Place[] {
  const [fu, fv] = farOf(anchor);
  const [du, dv] = [fu === 1 ? 1 : -1, fv === 1 ? 1 : -1];
  const at = (u: number, v: number, out: Pair, off = OUT): Place => ({ u, v, out, off, shift: [0, 0] });
  const u0 = id === "y" ? 0.5 : fu;
  const v0 = id === "x" ? 0.5 : fv;
  const out: Pair = id === "x" ? [du, 0] : id === "y" ? [0, dv] : [has(size[0]) ? du : 0, has(size[1]) ? dv : 0];
  const towards = (k: number) => [anchor[0] + (fu - anchor[0]) * k, anchor[1] + (fv - anchor[1]) * k];
  const list = [at(u0, v0, out), at(u0, v0, out, 2 * OUT)];
  if (id === "x") list.push(...[0.75, 0.25, 0.9, 0.1].map((v) => at(u0, v, out)));
  else if (id === "y") list.push(...[0.75, 0.25, 0.9, 0.1].map((u) => at(u, v0, out)));
  else for (const k of [0.75, 0.5, 0.25]) list.push(at(towards(k)[0], fv, [0, dv]), at(fu, towards(k)[1], [du, 0]));
  for (const off of [OUT, -OUT])
    for (const k of [1, 0.75, 0.5, 0.25]) {
      const [u, v] = towards(k);
      list.push(at(id === "y" ? 0.5 : u, id === "x" ? 0.5 : v, out, off));
    }
  return list;
}

/**
 * Where each handle lies: outside the frame, in the view and clear of what floats over it, apart from the reference point and the
 * other handles. Where nowhere by the frame will do, it is held at the view's edge.
 */
export function placeScaleHandles(view: {
  handles: readonly HandleId[];
  box: Box;
  anchor: Pair;
  toView: ToView;
  unit: number;
  inside: Rect;
  blocked: readonly Rect[];
  /** How far round its middle a handle is taken hold of, in the view's measure. */
  reach: number;
}): Partial<Record<HandleId, Place>> {
  const { handles, box, anchor, toView, unit, inside, blocked, reach } = view;
  const seen = ([x, y]: Spot) => x >= inside[0] + reach && x <= inside[2] - reach && y >= inside[1] + reach && y <= inside[3] - reach;
  const clear = ([x, y]: Spot) => blocked.every(([x0, y0, x1, y1]) => x < x0 - reach || x > x1 + reach || y < y0 - reach || y > y1 + reach);
  const taken: Spot[] = [toView(box.x + anchor[0] * box.width, box.y + anchor[1] * box.height)];
  const spaced = ([x, y]: Spot) => taken.every((t) => Math.hypot(x - t[0], y - t[1]) >= APART * unit);
  const places: Partial<Record<HandleId, Place>> = {};
  for (const id of handles) {
    const list = candidates(id, anchor, [box.width, box.height]);
    const first = (passes: (p: Spot) => boolean) => list.find((one) => passes(spotOf(box, one, toView, unit)));
    let place = first((p) => seen(p) && clear(p) && spaced(p)) ?? first((p) => seen(p) && clear(p));
    if (!place) {
      const [x, y] = spotOf(box, list[0], toView, unit);
      const held = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo + reach), Math.max(lo + reach, hi - reach));
      let to: Spot = [held(x, inside[0], inside[2]), held(y, inside[1], inside[3])];
      // Under something that floats there: down from under it, or up where there is no room below.
      for (const [x0, y0, x1, y1] of blocked) {
        if (to[0] < x0 - reach || to[0] > x1 + reach || to[1] < y0 - reach || to[1] > y1 + reach) continue;
        to = [to[0], y1 + 2 * reach <= inside[3] ? y1 + reach + unit : y0 - reach - unit];
      }
      place = { ...list[0], shift: [to[0] - x, to[1] - y] };
    }
    places[id] = place;
    taken.push(spotOf(box, place, toView, unit));
  }
  return places;
}
