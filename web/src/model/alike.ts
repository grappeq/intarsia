// Shapes of a part that are alike: the same bevel along the same kind of edge, the same hole to the same depth. What the panel of a
// step tied to the model offers to pick in one go. Free of the window and the core, so that it can be tested.

import type { Design, DesignRegion, Feature, Ring, Step } from "../core/types";
import { pickable } from "../state/layers";
import { chooseShape } from "./tie";
import { levelRows } from "./levels";
import { onOtherFace, shapeHidden } from "./tiedLook";
import { isPlainEdge } from "./features";
import { angleOfKey, type ShownFace } from "./shapeFaces";
import { stretchLength } from "./stretch";

/** How far two lengths may differ and still be one, mm. */
export const ALIKE_MM = 0.01;
/** How far two angles may differ and still be one, degrees. */
export const ALIKE_DEG = 0.01;

const near = (a: number, b: number, within: number) => Math.abs(a - b) <= within + 1e-9;
/** Equal to the tolerance, or both missing. */
const same = (a: number | undefined, b: number | undefined, within: number) => (a === undefined || b === undefined ? a === b : near(a, b, within));

const ringLength = (ring: Ring): number => ring.reduce((sum, p, i) => sum + Math.hypot(p[0] - ring[(i + 1) % ring.length][0], p[1] - ring[(i + 1) % ring.length][1]), 0);
const ringArea = (ring: Ring): number => Math.abs(ring.reduce((sum, p, i) => sum + p[0] * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * p[1], 0)) / 2;

/**
 * The size of a shape's outline, in measures that a turned or moved copy keeps: the length round the outline and each hole, and the
 * area it encloses. Not the bounding box, which a turn changes.
 */
export function outlineSize(region: Pick<DesignRegion, "outer" | "holes" | "open">): { length: number; area: number } {
  const rings = [region.outer, ...region.holes];
  return { length: rings.reduce((sum, ring) => sum + ringLength(ring), 0), area: region.open ? 0 : ringArea(region.outer) - region.holes.reduce((sum, ring) => sum + ringArea(ring), 0) };
}

/** How a hole ends: through, flat or in a point; a point with its angle. */
const holeDepth = (feature: Feature): number | undefined => (feature.top === undefined ? undefined : feature.top - feature.floor);

/** What is compared of a shape, worked out once. */
interface Measured {
  id: number;
  feature: Feature;
  size: { length: number; area: number };
  /** Of a bevel along part of its rim: how long the stretch is, mm. */
  stretch?: number;
}

const measured = (region: DesignRegion): Measured | null => (region.feature && !region.feature.lost ? { id: region.id, feature: region.feature, size: outlineSize(region), stretch: stretchLength(region) } : null);

/** Whether two outlines are one size: the length round to 0.01 mm, the area to what a 0.01 mm change of the outline makes of it (about 0.01 x length / 2). */
function sameSize(p: { length: number; area: number }, q: { length: number; area: number }): boolean {
  return near(p.length, q.length, ALIKE_MM) && near(p.area, q.area, (ALIKE_MM * Math.max(p.length, q.length)) / 2);
}

function measuresAlike(a: Measured, b: Measured): boolean {
  const [x, y] = [a.feature, b.feature];
  if (x.kind !== y.kind || x.model !== y.model) return false;
  // A shape of a direction on the 4th axis lies on the page of its angle: alike to those of that angle alone.
  if (angleOfKey(x.key) !== angleOfKey(y.key)) return false;
  if (x.kind === "edge") {
    if (!x.edge || !y.edge) return false;
    if (x.edge.side !== y.edge.side || !near(x.edge.width, y.edge.width, ALIKE_MM)) return false;
    if (!same(x.edge.angle, y.edge.angle, ALIKE_DEG) || !same(x.edge.radius, y.edge.radius, ALIKE_MM)) return false;
    // A plain edge has no width of its own: its line's height says how deep a bevel of it reaches and how wide it may be.
    if (isPlainEdge(x) && !near(x.floor, y.floor, ALIKE_MM)) return false;
    // A bevel along part of its rim is alike to one along part of a rim only, of a stretch as long: the rim's size counts as for the rest.
    if ((a.stretch === undefined) !== (b.stretch === undefined)) return false;
    if (a.stretch !== undefined && !near(a.stretch, b.stretch!, ALIKE_MM)) return false;
    return sameSize(a.size, b.size);
  }
  if (x.kind === "hole" || (x.kind === "area" && x.hole)) {
    if (!x.hole || !y.hole || x.hole.end !== y.hole.end || !near(x.hole.diameter, y.hole.diameter, ALIKE_MM)) return false;
    // A counterbore is a hole in an area: the area's outline counts too.
    if (x.kind === "area" && !sameSize(a.size, b.size)) return false;
    if (x.hole.end === "through") return true;
    if (!same(x.hole.angle, y.hole.angle, ALIKE_DEG)) return false;
    const [dx, dy] = [holeDepth(x), holeDepth(y)];
    return dx === undefined || dy === undefined ? same(x.floor, y.floor, ALIKE_MM) && dx === dy : near(dx, dy, ALIKE_MM);
  }
  return false;
}

/**
 * Whether two shapes of one part are alike: of one kind and, of an edge, with the same bevel width, side and bit angle (or
 * rounding), and an outline of the same size, and of a plain edge its line at the same height, and of a bevel along part of its rim, never alike to one all the way round and a stretch as long; of a hole or a way through, with the same diameter, depth (or both right through) and
 * kind of bottom, and of an area with a hole its outline of the same size too. Any other kind is never alike, not even to itself.
 * Measures equal to 0.01 mm, angles to 0.01 degrees.
 */
export function isAlike(a: DesignRegion, b: DesignRegion): boolean {
  const [x, y] = [measured(a), measured(b)];
  return x !== null && y !== null && measuresAlike(x, y);
}

/**
 * For each shape that has any, the ids of the others alike to it, in id order: as `isAlike` says it, pair by pair (A alike B and B
 * alike C leave A and C apart if they differ by more than the tolerance). Each shape is measured once, and only shapes of one kind
 * and part are held against each other.
 */
export function alikeGroups(regions: readonly DesignRegion[]): Map<number, number[]> {
  const buckets = new Map<string, Measured[]>();
  for (const region of regions) {
    const m = measured(region);
    if (!m || (m.feature.kind !== "edge" && m.feature.kind !== "hole" && !(m.feature.kind === "area" && m.feature.hole))) continue;
    const key = `${m.feature.model}/${m.feature.kind}`;
    buckets.set(key, [...(buckets.get(key) ?? []), m]);
  }
  const out = new Map<number, number[]>();
  for (const bucket of buckets.values())
    for (const a of bucket) {
      const others = bucket.filter((b) => b.id !== a.id && measuresAlike(a, b)).map((b) => b.id);
      if (others.length > 0) out.set(a.id, others.sort((p, q) => p - q));
    }
  return out;
}

/** The ids of the other shapes alike to shape `id`, in id order. */
export function alikeOf(regions: readonly DesignRegion[], id: number): number[] {
  const of = measured(regions.find((r) => r.id === id) ?? ({ feature: undefined } as unknown as DesignRegion));
  if (!of) return [];
  return regions.flatMap((r) => (r.id === id ? [] : [measured(r)])).filter((m): m is Measured => m !== null && measuresAlike(of, m)).map((m) => m.id).sort((p, q) => p - q);
}

/**
 * The shapes alike to `id` that a step could take in now: not yet picked, not on a hidden layer, not hidden with this step open (a
 * plain edge in a step that is no chamfer), and chosen by the same rule as a click.
 */
export function alikeToAdd(step: Step, design: Design | null | undefined, id: number, groups?: Map<number, number[]>, face: ShownFace = "top"): number[] {
  if (!design) return [];
  const can = pickable(design, false);
  const features = new Map(design.regions.map((r) => [r.id, r.feature]));
  return (groups ? (groups.get(id) ?? []) : alikeOf(design.regions, id)).filter(
    (other) => !step.regionIds.includes(other) && can(other) && !shapeHidden(features.get(other), step.task, false, face) && !onOtherFace(features.get(other), face) && "step" in chooseShape(step, design, other),
  );
}

/**
 * What the panel offers beside each picked shape: by its id, the shapes alike to it that the step could still take. Only the first
 * picked shape of a group has an entry, so that a group is offered once.
 */
export function alikeOffers(step: Step, design: Design | null | undefined, face: ShownFace = "top"): Map<number, number[]> {
  const offers = new Map<number, number[]>();
  if (!design) return offers;
  const covered = new Set<number>();
  const groups = alikeGroups(design.regions);
  for (const id of step.regionIds) {
    if (covered.has(id)) continue;
    const add = alikeToAdd(step, design, id, groups, face);
    if (add.length === 0) continue;
    offers.set(id, add);
    covered.add(id);
    (groups.get(id) ?? []).forEach((other) => covered.add(other));
  }
  return offers;
}

/** The step with these shapes picked, one after the other as a click in the drawing picks them; one it would refuse is left out. */
export function withShapesAdded(step: Step, design: Design, ids: readonly number[]): Step {
  let next = step;
  for (const id of ids) {
    if (next.regionIds.includes(id)) continue;
    const chosen = chooseShape(next, design, id);
    if ("step" in chosen) next = chosen.step;
  }
  return next;
}

/** What the button of a group says, and what it says pointed at, and to a screen reader, of picked shape `shape`. */
export const alikeWords = (count: number, shape?: number): { label: string; title: string; aria: string } => ({
  label: `+ ${count} alike`,
  title: count === 1 ? "Add the 1 other shape like this one" : `Add the ${count} other shapes like this one`,
  aria: count === 1 ? `Add the 1 shape like shape ${shape}` : `Add the ${count} shapes like shape ${shape}`,
});

/** A row of a tied step's table: a shape's own, or, with `key`, one of the levels picked of it. */
export interface TableRow {
  shape: number;
  key?: string;
}

/** Whether two rows of the table are one. */
export const sameRow = (a: TableRow, b: TableRow): boolean => a.shape === b.shape && a.key === b.key;

/** The rows of a tied step's table, in order: each shape's own, then the levels picked of it. `shapes`: the shapes' rows, as the table has them. */
export function tableRows(step: Step, design: Design | null | undefined, shapes: readonly number[]): TableRow[] {
  return shapes.flatMap((shape) => [{ shape }, ...levelRows(step, design, shape).map(({ key }) => ({ shape, key }))]);
}

/** Whether `step` still has a row for `row`: its shape, or the level of its shape. */
export function rowHeld(step: Step, design: Design | null | undefined, row: TableRow): boolean {
  if (!step.regionIds.includes(row.shape)) return false;
  return row.key === undefined || levelRows(step, design, row.shape).some(({ key }) => key === row.key);
}

/**
 * Where the keyboard focus goes when the button it was on goes with a row taken out: the row that comes next and stays, else the
 * one before it, else null, for the panel's heading, when no row is left. `rows`: the rows as they were; `held`: whether a row
 * stays, as a shape's levels go with it and an outline goes with its last level. The row taken out never stays.
 */
export function focusAfterTakeOut(rows: readonly TableRow[], taken: TableRow, held: (row: TableRow) => boolean = () => true): TableRow | null {
  const stays = (row: TableRow) => !sameRow(row, taken) && held(row);
  const left = rows.filter(stays);
  if (left.length === 0) return null;
  const at = rows.findIndex((row) => sameRow(row, taken));
  if (at < 0) return left[0];
  return rows.slice(at + 1).find(stays) ?? left[left.length - 1];
}

/** Where the focus is to go once a change to a step is seen: `row` (null for the panel's heading), the step being `from` before it. */
export interface FocusAfter {
  row: TableRow | null;
  from: Step;
}

/** The focus to move to `row` once the step is seen changed from `before` to `after`: none where the change changes nothing. */
export const focusWhenChanged = (row: TableRow | null, before: Step, after: Step): FocusAfter | null => (after === before ? null : { row, from: before });

/**
 * What a render with `step` does with the focus waiting, `to`: moves it to its row where the step has changed since, and drops it
 * either way, so that a change that changed nothing never moves the focus on a later render.
 */
export const focusOnRender = (to: FocusAfter | null, step: Step): { row: TableRow | null } | null => (to && to.from !== step ? { row: to.row } : null);
