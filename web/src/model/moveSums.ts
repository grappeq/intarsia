// The sums of the Move mode: the selection's box in the material, the steps a drag goes by and what it catches on, how far along an
// axis or across the material the pointer is, and the words of a drag. Free of the window and of three.js. Where the handles lie is
// `moveHandles.ts`'s.
//
// Places here are in the material's millimetres: X and Y from its lower left corner, Z up from its bottom.

import type { Design } from "../core/types";
import { heldByPart } from "../state/arrange";
import { partBox, partPickable, selectionBox, type ZRef } from "../state/arrangeParts";
import { pickable } from "../state/layers";
import type { Axis, V3 } from "./turnRings";

export const AXES: readonly Axis[] = ["x", "y", "z"];

/** The unit vector along each axis. */
export const UNITS: Record<Axis, V3> = { x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] };

/** A box in the material, its two corners. A drawn shape is flat, on the material's top. */
export interface Box3 {
  lo: V3;
  hi: V3;
}

export interface Ray {
  origin: V3;
  direction: V3;
}

/** The box of a selection: across, of all of it; up and down, of its parts, or the material's top where it has none. */
export function selectionBox3(design: Design, shapes: readonly number[], parts: readonly number[], thickness: number): Box3 | null {
  const box = selectionBox(design, shapes, parts);
  if (!box) return null;
  const chosen = new Set(parts);
  const models = (design.models ?? []).filter((model) => chosen.has(model.id));
  const lo = models.length ? Math.min(...models.map((model) => model.lift ?? 0)) : thickness;
  const hi = models.length ? Math.max(...models.map((model) => (model.lift ?? 0) + model.size[2])) : thickness;
  return { lo: [box.x, box.y, lo], hi: [box.x + box.width, box.y + box.height, hi] };
}

/** Where the reference point lies in its box, as a share of it along each axis. */
export const shares = (at: readonly [number, number], zRef: ZRef): V3 => [at[0], at[1], zRef === "top" ? 1 : zRef === "middle" ? 0.5 : 0];

export const pointIn = ({ lo, hi }: Box3, share: V3): V3 => [lo[0] + share[0] * (hi[0] - lo[0]), lo[1] + share[1] * (hi[1] - lo[1]), lo[2] + share[2] * (hi[2] - lo[2])];

export const boxMoved = ({ lo, hi }: Box3, by: V3): Box3 => ({ lo: [lo[0] + by[0], lo[1] + by[1], lo[2] + by[2]], hi: [hi[0] + by[0], hi[1] + by[1], hi[2] + by[2]] });

/** Which point of the selection is meant on an axis: its low side, its middle or its high side. */
export type Side = "min" | "mid" | "max";

/** A place to catch on, along one axis. */
export interface CatchPlace {
  v: number;
  /** The one point of the selection that catches on it; left out, either side does. A middle catches a middle alone. */
  own?: Side;
  /** How far across what it is of reaches, along the other of X and Y. */
  span: [number, number];
}

export type CatchPlaces = Record<Axis, CatchPlace[]>;

/**
 * What a selection can catch on: the material, and across it each drawn shape and each part that is not selected, a part by its box.
 * Those on a hidden layer are left out. Up and down, the material's bottom, top and middle.
 */
export function catchPlaces(design: Design, shapes: readonly number[], parts: readonly number[], thickness: number): CatchPlaces {
  const x: CatchPlace[] = [];
  const y: CatchPlace[] = [];
  const add = ([x0, y0, x1, y1]: readonly number[]) => {
    x.push({ v: x0, span: [y0, y1] }, { v: x1, span: [y0, y1] }, { v: (x0 + x1) / 2, own: "mid", span: [y0, y1] });
    y.push({ v: y0, span: [x0, x1] }, { v: y1, span: [x0, x1] }, { v: (y0 + y1) / 2, own: "mid", span: [x0, x1] });
  };
  const s = design.scale;
  const width = design.width * s;
  add([0, 0, width, design.height * s]);
  const chosen = new Set(shapes);
  const held = heldByPart(design);
  const seen = pickable(design, false);
  for (const region of design.regions) {
    if (chosen.has(region.id) || held(region) || !seen(region.id) || region.outer.length === 0) continue;
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [px, py] of region.outer) {
      x0 = Math.min(x0, px);
      x1 = Math.max(x1, px);
      y0 = Math.min(y0, py);
      y1 = Math.max(y1, py);
    }
    // As it lies in the material: a drawing may be mirrored and scaled.
    add(design.mirror ? [(design.width - x1) * s, y0 * s, (design.width - x0) * s, y1 * s] : [x0 * s, y0 * s, x1 * s, y1 * s]);
  }
  for (const model of design.models ?? []) if (!parts.includes(model.id) && partPickable(design, model.id)) add(partBox(model));
  const z: CatchPlace[] = [
    { v: 0, own: "min", span: [0, 0] },
    { v: thickness, own: "max", span: [0, 0] },
    { v: thickness / 2, own: "mid", span: [0, 0] },
  ];
  return { x, y, z };
}

/** How near the pointer brings a side for it to catch, on the screen, px, and at most, mm. */
export const CATCH_PX = 7;
export const CATCH_MOST = 2.5;

/** How near that is, mm, where a millimetre shows as `pxPerMm` pixels. */
export const catchWithin = (pxPerMm: number): number => Math.min(CATCH_MOST, CATCH_PX / Math.max(0.4, pxPerMm));

export interface StepKeys {
  shift?: boolean;
  ctrl?: boolean;
}

export interface Caught extends CatchPlace {
  axis: Axis;
}

/**
 * How far a drag of `d` mm along `axis` goes. `shown` is the place of the reference point on it as its field shows it, and `box`
 * the selection's sides on it, both as the drag began. It goes by whole millimetres of the place, with Shift by tens, with Ctrl
 * free; without either, a side or the middle near enough to a place of `places` catches on it, the nearest first.
 */
export function stepMove(axis: Axis, d: number, keys: StepKeys, { shown, box, places, within }: { shown: number; box: [number, number]; places: readonly CatchPlace[]; within: number }): { by: number; caught: Caught | null } {
  if (keys.ctrl) return { by: d, caught: null };
  if (keys.shift) return { by: Math.round((shown + d) / 10) * 10 - shown + 0, caught: null };
  const own: Record<Side, number> = { min: box[0], mid: (box[0] + box[1]) / 2, max: box[1] };
  let by = 0;
  let caught: Caught | null = null;
  let off = Infinity;
  for (const place of places) {
    for (const side of place.own ? [place.own] : (["min", "max"] as const)) {
      const to = place.v - own[side];
      const away = Math.abs(to - d);
      if (away <= within && away < off - 1e-9) [by, off, caught] = [to, away, { ...place, axis }];
    }
  }
  return caught ? { by, caught } : { by: Math.round(shown + d) - shown + 0, caught: null };
}

/** How far along the axis through `w` the pointer is: where its line of sight comes nearest to that line. Null seen end on. */
export function alongAxis({ origin, direction }: Ray, w: V3, axis: Axis): number | null {
  const u = UNITS[axis];
  const length = Math.hypot(...direction);
  const dir = direction.map((v) => v / length);
  const q = [origin[0] - w[0], origin[1] - w[1], origin[2] - w[2]];
  const dot = (a: readonly number[], b: readonly number[]) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const k = dot(dir, u);
  const n = 1 - k * k;
  if (!(n >= 0.01)) return null;
  const t = (dot(q, u) - k * dot(q, dir)) / n;
  return Number.isFinite(t) ? t : null;
}

/** The sine of the angle of sight under which the view is nearly level: 15°. */
export const LEVEL = Math.sin((15 * Math.PI) / 180);

/** How steeply a line of sight looks down or up, as a sine. */
export const steepness = ({ direction }: Ray): number => Math.abs(direction[2]) / Math.hypot(...direction);

/** Where the line of sight meets the level `z`; null where it runs along it, or meets it behind the eye. */
export function onLevel({ origin, direction }: Ray, z: number): V3 | null {
  if (!(steepness({ origin, direction }) >= 0.02)) return null;
  const s = (z - origin[2]) / direction[2];
  return s > 0 && Number.isFinite(s) ? [origin[0] + s * direction[0], origin[1] + s * direction[1], z] : null;
}

/** A distance of a drag as it is said: with its sign, a true minus, and at most two decimals. */
export function signed(mm: number): string {
  const v = Math.round(mm * 100) / 100 + 0;
  return `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v)}`;
}

/** What a drag says: along one axis how far, across the material how far each way. */
export const moveLabel = (kind: Axis | "body", by: V3): string => (kind === "body" ? `${signed(by[0])} × ${signed(by[1])} mm` : `${signed(by[AXES.indexOf(kind)])} mm`);

/** The outline of a box's plan at the level `z`, as four lines. */
export function levelOutline({ lo, hi }: Box3, z: number): [V3, V3][] {
  const corners: V3[] = [
    [lo[0], lo[1], z],
    [hi[0], lo[1], z],
    [hi[0], hi[1], z],
    [lo[0], hi[1], z],
  ];
  return corners.map((from, i) => [from, corners[(i + 1) % 4]]);
}

/**
 * The lines that show what was caught, `box` being the selection where it now is: across the material a line over both boxes, `past`
 * mm beyond them; up and down, the material's outline at that height.
 */
export function caughtLines(caught: readonly Caught[], box: Box3, material: V3, past: number): [V3, V3][] {
  return caught.flatMap(({ axis, v, span }): [V3, V3][] => {
    if (axis === "z") return levelOutline({ lo: [0, 0, 0], hi: material }, v);
    const other = axis === "x" ? 1 : 0;
    const ends = [Math.min(box.lo[other], span[0]) - past, Math.max(box.hi[other], span[1]) + past];
    const [a, b] = ends.map((end): V3 => (axis === "x" ? [v, end, box.hi[2]] : [end, v, box.hi[2]]));
    return [[a, b]];
  });
}
