// Tabs put where they are wanted, and edges kept free of tabs: places on the
// outer outline of a step's shapes, kept as an edge of the stored points and a
// fraction along it (`TabAt`, `TabFree` in core/types.ts). Moving, scaling,
// stretching and turning a shape keep its points in their order, so a place
// stays on the same spot of the shape with nothing to do. Mirroring reverses
// the order, and a model's shapes are written anew: what follows them here.
// Free of the window, so that it can be tested.

import type { BuiltTab, Design, DesignRegion, Project, Ring, Step, TabAt, TabFree, TabsBy, Task } from "../core/types";
import { carrying, sameStanding } from "../model/features";
import { heldByPart, mirrorShapes } from "./arrange";

type Pt = [number, number];
type Outline = Pick<DesignRegion, "outer" | "open">;

/** The types of step that hold their shapes with tabs on the shapes' outlines, and take places. */
export const PLACES_TAKEN_BY = ["contour", "flat"] as const;

/** Whether a step of this kind takes places: a contour, and a flat inlay of loose inserts. A plug on a backer is cut out round a rectangle. */
export function takesPlaces(task: Task): boolean {
  return task.type === "contour" || (task.type === "flat" && task.insertStyle !== "backer");
}

/** Whether a click on the drawing can place a step's tabs: it takes places, and its tabs are on. */
export function tabsPlaceable(task: Task): boolean {
  return takesPlaces(task) && (task as { tabs?: boolean }).tabs === true;
}

/**
 * The three ways a step's tabs are set, as the tiles of its Tabs section name them: none; evenly, worked out along each outline
 * from the tab spacing and kept off the edges kept free; or by hand, only those placed.
 */
export type TabsWay = "none" | "evenly" | "hand";

/**
 * How a step's tabs are set while it has them, as it is cut: "hand" only for a step that takes places and is set so, else "spacing".
 * A flat inlay set by hand and then made one plug on a backer keeps "hand" in its task, and is cut evenly.
 */
export function tabsByUsed(task: Task): TabsBy {
  return (task as { tabsBy?: TabsBy }).tabsBy === "hand" && takesPlaces(task) ? "hand" : "spacing";
}

/** How a step's tabs are set. A plug's blank and a V-carve inlay's take theirs evenly; so does any step without `tabsBy` "hand". */
export function tabsWay(task: Task): TabsWay {
  if ((task as { tabs?: boolean }).tabs !== true) return "none";
  return tabsByUsed(task) === "hand" ? "hand" : "evenly";
}

/** What a step's Tabs section shows: the tiles, the one chosen, and under them what that one needs. */
export interface TabsShown {
  ways: TabsWay[];
  chosen: TabsWay;
  /** The tabs' width and thickness. */
  size: boolean;
  /** Their spacing, beside the size. */
  spacing: boolean;
  /** What is set on the drawing: "Place a tab" or "Keep an edge free", what is set, Clear, and by hand "Start from the even ones". */
  places: boolean;
  /** "A V-bit leaves no tabs." */
  vbit: boolean;
}

/**
 * What a step's Tabs section shows. A step that takes places, a contour (tied to a model or not) or loose inserts, has the three
 * tiles, and under the one chosen its size and what it sets on the drawing. A plug's blank has None and Evenly. A contour cut with a
 * V-bit leaves no tabs: None and Evenly, so that tabs left on can be turned off, and the warning while they are on; nothing else.
 */
export function tabsShown(task: Task, vbit = false): TabsShown {
  const way = tabsWay(task);
  if (vbit) {
    const chosen = way === "none" ? "none" : "evenly";
    return { ways: ["none", "evenly"], chosen, size: false, spacing: false, places: false, vbit: chosen !== "none" };
  }
  const places = takesPlaces(task);
  return {
    ways: places ? ["none", "evenly", "hand"] : ["none", "evenly"],
    chosen: way,
    size: way !== "none",
    spacing: way === "evenly",
    places: places && way !== "none",
    vbit: false,
  };
}

/**
 * The task with its tabs set as a tile says: None turns them off; Evenly and By hand turn them on, worked out or only those placed.
 * What is placed and what is kept free stay in the task whichever is chosen, so that going back loses nothing. A task without tabs
 * is given back as it is; one that cannot be placed on is never put by hand.
 */
export function withTabsWay(task: Task, way: TabsWay): Task {
  if (!("tabs" in task)) return task;
  if (way === "none") return { ...task, tabs: false } as Task;
  if (task.type !== "contour" && task.type !== "flat") return { ...task, tabs: true } as Task;
  const { tabsBy: _by, ...rest } = task;
  return { ...rest, tabs: true, ...(way === "hand" && takesPlaces(task) ? { tabsBy: "hand" as const } : {}) } as Task;
}

/** Whether a mode of the drawing sets anything of the step's tabs as they are set: placing only by hand, keeping edges free only evenly. */
export function modeOffered(task: Task, mode: "place" | "free"): boolean {
  if (!tabsPlaceable(task)) return false;
  return tabsWay(task) === (mode === "place" ? "hand" : "evenly");
}

/**
 * The run of an outline a free stretch covers, in the outline's own millimetres: from the point of `from` along the points to the
 * point of `to`; the whole outline, closed, when the two are one.
 */
export function freeRun(region: Outline, free: Pick<TabFree, "from" | "to">): Pt[] {
  const ring = region.outer;
  const n = ring.length;
  if (n < 2) return [];
  if (free.from === free.to && !region.open) return [...ring.map((p): Pt => [p[0], p[1]]), [ring[0][0], ring[0][1]]];
  const out: Pt[] = [pointOnRing(ring, free.from)];
  // The points between, round past the last one where the stretch goes on from there.
  const span = free.to >= free.from ? free.to - free.from : free.to + n - free.from;
  for (let i = Math.floor(free.from) + 1; i < free.from + span; i++) out.push([ring[i % n][0], ring[i % n][1]]);
  out.push(pointOnRing(ring, free.to));
  return out;
}

/** A step's places, empty for a step that has none or cannot have them. */
export function placesOf(task: Task): { tabsAt: TabAt[]; tabsFree: TabFree[] } {
  if (task.type !== "contour" && task.type !== "flat") return { tabsAt: [], tabsFree: [] };
  return { tabsAt: task.tabsAt ?? [], tabsFree: task.tabsFree ?? [] };
}

/** What of a step's places its tabs use as they are set: by hand those placed, evenly the edges kept free, none without tabs. */
export function placesUsed(task: Task): { tabsAt: TabAt[]; tabsFree: TabFree[] } {
  const { tabsAt, tabsFree } = placesOf(task);
  const way = tabsWay(task);
  return { tabsAt: way === "hand" ? tabsAt : [], tabsFree: way === "evenly" ? tabsFree : [] };
}

/** The task without the places its tabs use as they are set (`placesUsed`): Clear. The others are kept. */
export function withUsedCleared(task: Task): Task {
  const { tabsAt, tabsFree } = placesOf(task);
  const way = tabsWay(task);
  return withPlaces(task, way === "hand" ? [] : tabsAt, way === "evenly" ? [] : tabsFree);
}

/** Whether a step has any places set. */
export function hasPlaces(task: Task): boolean {
  const { tabsAt, tabsFree } = placesOf(task);
  return tabsAt.length > 0 || tabsFree.length > 0;
}

/** The task with these places: an empty list is left out, as in the file. A task of another type is given back as it is. */
export function withPlaces(task: Task, tabsAt: TabAt[], tabsFree: TabFree[]): Task {
  if (task.type !== "contour" && task.type !== "flat") return task;
  const { tabsAt: _a, tabsFree: _f, ...rest } = task;
  return { ...rest, ...(tabsAt.length > 0 ? { tabsAt } : {}), ...(tabsFree.length > 0 ? { tabsFree } : {}) } as Task;
}

/** How many edges an outline has: a closed one one to each point, an open line one fewer. */
export function edgeCount(region: Outline): number {
  const n = region.outer.length;
  return region.open ? Math.max(0, n - 1) : n;
}

/** Whether `at` is a place on the outline: 0 to below its number of points. An open line takes no tabs, as the core cuts it: none on it. */
export function isPlace(region: Outline, at: number): boolean {
  const n = region.outer.length;
  if (region.open || !Number.isFinite(at) || n < 2 || at < 0) return false;
  return at < n;
}

/** A place brought into 0 to below n, for a closed outline of n points. */
function wrap(at: number, n: number): number {
  const v = at % n;
  return v < 0 ? v + n : v;
}

/** A place as kept: to a millionth of an edge, and on a closed outline below its number of points. */
function tidy(at: number, region: Outline): number {
  const n = region.outer.length;
  const v = Math.round(at * 1e6) / 1e6;
  return region.open ? Math.min(Math.max(v, 0), n - 1) : wrap(v, n);
}

/** The point of a place on a ring, in the ring's own millimetres. */
export function pointOnRing(ring: Ring, at: number): Pt {
  const n = ring.length;
  const i = Math.floor(at);
  const f = at - i;
  const a = ring[wrap(i, n)];
  const b = ring[wrap(i + 1, n)];
  return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
}

/**
 * Where a point of a shape lies on the board, as the canvas places it: a drawn shape through the drawing's scale and mirroring, a
 * model's shape as it is, in the stock's millimetres. Every drawing is normalised once opened, which makes the two the same.
 */
export function onBoard(design: Pick<Design, "width" | "scale" | "mirror">, region: Pick<DesignRegion, "feature">, [x, y]: Pt): Pt {
  if (region.feature) return [x, y];
  return [(design.mirror ? design.width - x : x) * design.scale, y * design.scale];
}

/** The point of a place of a shape on the board. */
export function placePoint(design: Pick<Design, "width" | "scale" | "mirror">, region: DesignRegion, at: number): Pt {
  return onBoard(design, region, pointOnRing(region.outer, at));
}

/** The nearest place on an outline to a point on the board. */
export interface Nearest {
  shape: number;
  at: number;
  /** mm on the board. */
  distance: number;
  /** The place's point on the board. */
  point: Pt;
}

/** The nearest place on the outer outlines of these shapes to a point on the board, but for open lines, which take no tabs; null when none has an outline. */
export function nearestPlace(design: Pick<Design, "width" | "scale" | "mirror">, regions: readonly DesignRegion[], p: Pt): Nearest | null {
  let best: Nearest | null = null;
  for (const region of regions) {
    if (region.open) continue;
    const ring = region.outer;
    const edges = edgeCount(region);
    for (let i = 0; i < edges; i++) {
      const a = onBoard(design, region, ring[i]);
      const b = onBoard(design, region, ring[(i + 1) % ring.length]);
      const dx = b[0] - a[0];
      const dy = b[1] - a[1];
      const len2 = dx * dx + dy * dy;
      const t = len2 > 0 ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2)) : 0;
      const point: Pt = [a[0] + t * dx, a[1] + t * dy];
      const distance = Math.hypot(p[0] - point[0], p[1] - point[1]);
      if (!best || distance < best.distance) best = { shape: region.id, at: tidy(i + t, region), distance, point };
    }
  }
  return best;
}

/** How sharp a turn at a point of an outline is to be a corner, degrees. */
export const CORNER = 20;

/** The points of an outline where it turns by more than `corner` degrees; on an open line its two ends too. */
export function corners(region: Outline, corner = CORNER): number[] {
  const ring = region.outer;
  const n = ring.length;
  if (n < 2) return [];
  const edge = (i: number): Pt | null => {
    const a = ring[wrap(i, n)];
    const b = ring[wrap(i + 1, n)];
    const v: Pt = [b[0] - a[0], b[1] - a[1]];
    return Math.hypot(v[0], v[1]) > 1e-9 ? v : null;
  };
  const limit = Math.cos((corner * Math.PI) / 180);
  const out: number[] = [];
  for (let i = 0; i < n; i++) {
    if (region.open && (i === 0 || i === n - 1)) {
      out.push(i);
      continue;
    }
    // The edges into and out of the point, past any of no length.
    let into: Pt | null = null;
    for (let k = 1; k <= n && !into; k++) {
      if (region.open && i - k < 0) break;
      into = edge(i - k);
    }
    let out_: Pt | null = null;
    for (let k = 0; k < n && !out_; k++) {
      if (region.open && i + k >= n - 1) break;
      out_ = edge(i + k);
    }
    if (!into || !out_) continue;
    const cos = (into[0] * out_[0] + into[1] * out_[1]) / (Math.hypot(...into) * Math.hypot(...out_));
    if (cos < limit) out.push(i);
  }
  return out;
}

/**
 * The edge of an outline round a place: from the place back and on to the nearest corner each way (`corners`), so that a straight
 * side is one edge, and so is a smooth arc drawn as many short ones. An outline with no corner is all one edge: from == to.
 */
export function edgeAround(region: Outline, at: number, corner = CORNER): { from: number; to: number } {
  const n = region.outer.length;
  const turns = new Set(corners(region, corner));
  if (turns.size === 0) return { from: 0, to: 0 };
  const edges = edgeCount(region);
  const e = Math.min(Math.max(Math.floor(at), 0), edges - 1);
  let from = e;
  for (let k = 0; k < n && !turns.has(from); k++) from = region.open ? from - 1 : wrap(from - 1, n);
  let to = region.open ? e + 1 : wrap(e + 1, n);
  for (let k = 0; k < n && !turns.has(to); k++) to = region.open ? to + 1 : wrap(to + 1, n);
  return { from, to };
}

/** Whether a place lies in a free stretch of an outline of n points: from `from` forward to `to`, round past the last point; all of it when the two are one. */
export function inFree(free: Pick<TabFree, "from" | "to">, at: number): boolean {
  if (free.from === free.to) return true;
  return free.from < free.to ? at >= free.from && at <= free.to : at >= free.from || at <= free.to;
}

/** A place on an outline of n points mirrored, whose points run the other way round after it: at' = (n - 1 - at) mod n. */
export function mirroredPlace(n: number, at: number): number {
  return wrap(Math.round((n - 1 - at) * 1e6) / 1e6, n);
}

/** A free stretch of an outline of n points mirrored: its ends change places. */
export function mirroredFree(n: number, free: TabFree): TabFree {
  return { shape: free.shape, from: mirroredPlace(n, free.to), to: mirroredPlace(n, free.from) };
}

/** How the places on one shape go: each moved by `f`, and with `swap` a free stretch's ends change places, its outline running the other way round. */
type PlaceMove = { f: (at: number) => number; swap?: boolean };

/** The step with each of its places on the shapes `change` gives a move for moved by it; one it gives null for is dropped, undefined left. */
function mapPlaces(step: Step, change: (shape: number) => PlaceMove | null | undefined, dropped?: { tabs: number; free: number }): Step {
  if (!hasPlaces(step.task)) return step;
  const { tabsAt, tabsFree } = placesOf(step.task);
  let changed = false;
  const at: TabAt[] = [];
  for (const tab of tabsAt) {
    const f = change(tab.shape);
    if (f === undefined) at.push(tab);
    else if (f === null) {
      changed = true;
      if (dropped) dropped.tabs++;
    } else {
      changed = true;
      at.push({ shape: tab.shape, at: f.f(tab.at) });
    }
  }
  const free: TabFree[] = [];
  for (const one of tabsFree) {
    const f = change(one.shape);
    if (f === undefined) free.push(one);
    else if (f === null) {
      changed = true;
      if (dropped) dropped.free++;
    } else {
      changed = true;
      free.push(f.swap ? { shape: one.shape, from: f.f(one.to), to: f.f(one.from) } : { shape: one.shape, from: f.f(one.from), to: f.f(one.to) });
    }
  }
  return changed ? { ...step, task: withPlaces(step.task, at, free) } : step;
}

/**
 * The project with the shapes mirrored (`mirrorShapes`) and the steps' places on them with them, in one change, so that one undo
 * takes both back. A mirrored outline's points run the other way round: its places are rewritten, a free stretch's ends swapped.
 * An open line keeps its order, and its places. A model's shape is not mirrored.
 */
export function mirrorProject(project: Project, ids: number[], axis: "x" | "y"): Project {
  if (!project.design) return project;
  const design = mirrorShapes(project.design, ids, axis);
  if (design === project.design) return project;
  const held = heldByPart(project.design);
  const wanted = new Set(ids);
  const flipped = new Map(project.design.regions.filter((r) => wanted.has(r.id) && !held(r) && !r.open).map((r) => [r.id, r.outer.length]));
  const steps = project.steps.map((step) =>
    mapPlaces(step, (shape) => {
      const n = flipped.get(shape);
      return n === undefined ? undefined : { f: (at: number) => mirroredPlace(n, at), swap: true };
    }),
  );
  return { ...project, design, steps: steps.some((s, i) => s !== project.steps[i]) ? steps : project.steps };
}

/**
 * The steps' places after a drawing that an older app mirrored as a whole is normalised (`normaliseDesign`): its drawn outlines then
 * run the other way round. Nothing changes for a drawing that is not mirrored.
 */
export function placesNormalised(steps: Step[], design: Design): Step[] {
  if (!design.mirror) return steps;
  const flipped = new Map(design.regions.filter((r) => !r.feature && !r.open).map((r) => [r.id, r.outer.length]));
  const out = steps.map((step) =>
    mapPlaces(step, (shape) => {
      const n = flipped.get(shape);
      return n === undefined ? undefined : { f: (at: number) => mirroredPlace(n, at), swap: true };
    }),
  );
  return out.some((s, i) => s !== steps[i]) ? out : steps;
}

/**
 * The steps without the places that are none: on a shape the step no longer has, or that is not in the drawing, or past the end
 * of its outline; and every place of a step that cannot have them. The same list when nothing goes.
 */
export function stepsWithPlacesKept(steps: Step[], design: Design | null): Step[] {
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  const out = steps.map((step) => {
    if (!hasPlaces(step.task)) return step;
    const has = new Set(step.regionIds);
    const { tabsAt, tabsFree } = placesOf(step.task);
    const ok = (shape: number, ...at: number[]) => {
      const region = regions.get(shape);
      return has.has(shape) && region !== undefined && at.every((a) => isPlace(region, a));
    };
    const at = tabsAt.filter((t) => ok(t.shape, t.at));
    const free = tabsFree.filter((f) => ok(f.shape, f.from, f.to));
    return at.length === tabsAt.length && free.length === tabsFree.length ? step : { ...step, task: withPlaces(step.task, at, free) };
  });
  return out.some((s, i) => s !== steps[i]) ? out : steps;
}

/** How near two points of a ring rewritten are to be the same point, mm. */
const SAME = 1e-3;

/**
 * Whether ring `after` holds the points of ring `before`, perhaps starting at another point: gives the shift, k, that takes point i
 * of `before` to point i + k of `after`, the smallest there is; null when it is any other ring. An open line only from the same end.
 */
export function ringFollows(before: Ring, after: Ring, open = false): number | null {
  const n = before.length;
  if (after.length !== n || n === 0) return null;
  const same = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1]) <= SAME;
  for (let k = 0; k < (open ? 1 : n); k++) {
    if (!same(before[0], after[k])) continue;
    let fits = true;
    for (let i = 1; i < n && fits; i++) fits = same(before[i], after[(i + k) % n]);
    if (fits) return k;
  }
  return null;
}

/** What following places through a change of the drawing came to: the project, and how many places were dropped. */
export interface Followed {
  project: Project;
  dropped: { tabs: number; free: number };
}

/**
 * The project after a change of the drawing, with the places on a model's shapes whose outlines were written anew (`after` against
 * `before`) followed: where the new outline is the old one moved as its part was moved, turned or lifted, perhaps starting at another
 * point, they go with it; otherwise they
 * are dropped, never kept on an outline that changed under them, and counted. Drawn shapes are left to the changes that change them:
 * moving, scaling, stretching and turning keep the order of their points, and mirroring rewrites their places itself.
 */
export function followPlaces(before: Project, after: Project): Followed {
  const dropped = { tabs: 0, free: 0 };
  if (!before.design || !after.design || before.design === after.design || !after.steps.some((s) => hasPlaces(s.task))) return { project: after, dropped };
  const was = new Map(before.design.regions.map((r) => [r.id, r]));
  const now = new Map(after.design.regions.map((r) => [r.id, r]));
  const shifts = new Map<number, PlaceMove | null | undefined>();
  const change = (shape: number) => {
    if (shifts.has(shape)) return shifts.get(shape);
    const old = was.get(shape);
    const fresh = now.get(shape);
    let f: PlaceMove | null | undefined;
    if (!old || !fresh || !fresh.feature || old.outer === fresh.outer) f = undefined;
    else {
      // Where the old outline went with its part, moved, turned or lifted: the new one is to hold those points.
      const id = fresh.feature.model;
      const [was_, is] = [before.design!.models?.find((m) => m.id === id), after.design!.models?.find((m) => m.id === id)];
      const carry = was_ && is && sameStanding(was_, is) ? carrying(was_, is) : null;
      const expected = carry ? carry({ outer: old.outer, holes: [] }).outer : old.outer;
      const k = ringFollows(expected, fresh.outer, fresh.open === true);
      const n = fresh.outer.length;
      f = k === null ? null : k === 0 ? undefined : { f: (at: number) => wrap(Math.round((at + k) * 1e6) / 1e6, n) };
    }
    shifts.set(shape, f);
    return f;
  };
  const steps = after.steps.map((step) => mapPlaces(step, change, dropped));
  return { project: steps.some((s, i) => s !== after.steps[i]) ? { ...after, steps } : after, dropped };
}

/** One short line for places dropped by a change, or null for none. */
export function droppedWords(dropped: { tabs: number; free: number }): string | null {
  const parts = [
    ...(dropped.tabs > 0 ? [`${dropped.tabs} placed tab${dropped.tabs === 1 ? "" : "s"}`] : []),
    ...(dropped.free > 0 ? [`${dropped.free} free edge${dropped.free === 1 ? "" : "s"}`] : []),
  ];
  if (parts.length === 0) return null;
  const many = dropped.tabs + dropped.free > 1;
  return `${parts.join(" and ")} dropped: ${many ? "their outlines" : "its outline"} changed. Undo puts ${many ? "them" : "it"} back.`;
}

/** The places of a task on one shape, as text to tell two apart. */
function placesOn(task: Task, shape: number): string {
  const { tabsAt, tabsFree } = placesOf(task);
  return JSON.stringify([tabsAt.filter((t) => t.shape === shape), tabsFree.filter((f) => f.shape === shape)]);
}

/**
 * The task a step has after an undo or a redo takes the drawing back to `old`, the project the step was in then: `now` as it is,
 * and `left` as the step was right after the change now taken back, when that is known. The places on a shape go back to `old`'s
 * only where that change rewrote them, a mirroring or a model's shapes written anew, and they are as it left them: anything else
 * done to them since is kept, as is what was set on a shape that was only moved, scaled or turned, which keeps them true.
 */
export function placesAfterUndo(now: Task, old: Task, left: Task | undefined): Task {
  if (!left || now.type !== old.type || left.type !== old.type || (now.type !== "contour" && now.type !== "flat")) return now;
  const shapes = new Set([now, old, left].flatMap((task) => [...placesOf(task).tabsAt, ...placesOf(task).tabsFree].map((p) => p.shape)));
  const back = [...shapes].filter((shape) => placesOn(left, shape) !== placesOn(old, shape) && placesOn(now, shape) === placesOn(left, shape));
  if (back.length === 0) return now;
  const from = (task: Task, keep: (shape: number) => boolean) => {
    const { tabsAt, tabsFree } = placesOf(task);
    return { tabsAt: tabsAt.filter((t) => keep(t.shape)), tabsFree: tabsFree.filter((f) => keep(f.shape)) };
  };
  const kept = from(now, (shape) => !back.includes(shape));
  const put = from(old, (shape) => back.includes(shape));
  return withPlaces(now, [...put.tabsAt, ...kept.tabsAt], [...put.tabsFree, ...kept.tabsFree]);
}

/** What of a step's last made files tells their tabs: as the store's `Output` holds them. */
export interface MadeFiles {
  stepId: string;
  project: Project;
  parts: Partial<Record<"pocket" | "plug", { built: { tabs?: BuiltTab[] } }>>;
}

/**
 * The tabs a step's last made files leave, by part, while those files were made from the project as it is now: none of a step
 * changed since, or of another step. Null where there are none to say, or the core gave none.
 */
export function freshTabs(output: MadeFiles | null | undefined, stepId: string, project: Project): { part: "pocket" | "plug"; tab: BuiltTab }[] | null {
  if (!output || output.stepId !== stepId || output.project !== project) return null;
  const parts = (["pocket", "plug"] as const).filter((p) => output.parts[p]?.built.tabs !== undefined);
  if (parts.length === 0) return null;
  return parts.flatMap((part) => output.parts[part]!.built.tabs!.map((tab) => ({ part, tab })));
}

/** How near a placed tab a point on the board is to be on it, mm. */
export const ON_TAB = 1.5;

/**
 * A step's tabs after a click on the board in "Place a tab": a click on a placed tab takes it away; one on or near an outline of
 * the step's shapes, within `within` mm, puts a tab at the nearest point of it. The same step when the click is on neither.
 */
export function tabClicked(design: Design, step: Step, p: Pt, within: number, onTab = ON_TAB): Step {
  if (!takesPlaces(step.task)) return step;
  const { tabsAt, tabsFree } = placesOf(step.task);
  const regions = new Map(design.regions.map((r) => [r.id, r]));
  let hit = -1;
  let hitDist = Infinity;
  tabsAt.forEach((tab, i) => {
    const region = regions.get(tab.shape);
    if (!region) return;
    const q = placePoint(design, region, tab.at);
    const d = Math.hypot(q[0] - p[0], q[1] - p[1]);
    if (d <= onTab && d < hitDist) [hit, hitDist] = [i, d];
  });
  if (hit >= 0) return { ...step, task: withPlaces(step.task, tabsAt.filter((_, i) => i !== hit), tabsFree) };
  const near = nearestPlace(design, stepOutlines(design, step), p);
  if (!near || near.distance > within) return step;
  return { ...step, task: withPlaces(step.task, [...tabsAt, { shape: near.shape, at: near.at }], tabsFree) };
}

/**
 * A step's free edges after a click on the board in "Keep an edge free": on or near an outline of the step's shapes, within
 * `within` mm, a click on a free stretch takes it away, and one elsewhere keeps the edge there free (`edgeAround`). The same step
 * when the click is on no outline.
 */
export function freeClicked(design: Design, step: Step, p: Pt, within: number): Step {
  if (!takesPlaces(step.task)) return step;
  const near = nearestPlace(design, stepOutlines(design, step), p);
  if (!near || near.distance > within) return step;
  const { tabsAt, tabsFree } = placesOf(step.task);
  const on = tabsFree.findIndex((f) => f.shape === near.shape && inFree(f, near.at));
  if (on >= 0) return { ...step, task: withPlaces(step.task, tabsAt, tabsFree.filter((_, i) => i !== on)) };
  const region = design.regions.find((r) => r.id === near.shape)!;
  return { ...step, task: withPlaces(step.task, tabsAt, [...tabsFree, { shape: near.shape, ...edgeAround(region, near.at) }]) };
}

/** The shapes of a step whose outlines take places: those in the drawing, but for an open line, which the core leaves no tabs on, and a model's shape it no longer has (lost). */
export function stepOutlines(design: Design, step: Pick<Step, "regionIds">): DesignRegion[] {
  const has = new Set(step.regionIds);
  return design.regions.filter((r) => has.has(r.id) && !r.open && r.outer.length >= 2 && !r.feature?.lost);
}

/** What a step's places come to as its tabs are set, as a short report: "2 placed" by hand, "1 edge free" evenly; empty for none. */
export function placesWords(task: Task): string {
  const { tabsAt, tabsFree } = placesUsed(task);
  return [
    ...(tabsAt.length > 0 ? [`${tabsAt.length} placed`] : []),
    ...(tabsFree.length > 0 ? [`${tabsFree.length} edge${tabsFree.length === 1 ? "" : "s"} free`] : []),
  ].join(", ");
}

/**
 * What a key does while the drawing places tabs or keeps edges free: Escape ends the mode, and is heard by nothing else ("end"); typed
 * in a field, it ends the mode and the field has it too ("share"). Any other key is not the mode's ("pass").
 */
export function escapeOnMode(key: string, target: Pick<Element, "closest"> | null): "end" | "share" | "pass" {
  if (key !== "Escape") return "pass";
  return target?.closest("input, select, textarea") ? "share" : "end";
}

/** The part of a step whose file cuts round its shapes' outlines with tabs: a contour's own file, a flat inlay's inserts. */
export function tabbedPart(task: Task): "pocket" | "plug" {
  return task.type === "flat" ? "plug" : "pocket";
}

/** The project with the step's tabs set evenly, as "Start from the even ones" builds it. */
export function asEvenly(project: Project, stepId: string): Project {
  return { ...project, steps: project.steps.map((step) => (step.id === stepId ? { ...step, task: withTabsWay(step.task, "evenly") } : step)) };
}

/**
 * The places on a step's outlines of the tabs a file leaves: each at the point of an outline of the step's shapes nearest the
 * tab's middle, as an agent's { x, y } is placed. A place that two tabs come to is one.
 */
export function placesOfTabs(design: Design, step: Pick<Step, "regionIds">, tabs: readonly Pick<BuiltTab, "at">[]): TabAt[] {
  const outlines = stepOutlines(design, step);
  const out: TabAt[] = [];
  for (const tab of tabs) {
    const near = nearestPlace(design, outlines, tab.at);
    if (near && !out.some((t) => t.shape === near.shape && t.at === near.at)) out.push({ shape: near.shape, at: near.at });
  }
  return out;
}

/**
 * The project with the places "Start from the even ones" came to put on a step, while the step is there and its tabs are still set
 * by hand when they come; else the project as it is. What it keeps free stays.
 */
export function withEvenStart(project: Project, stepId: string, tabsAt: TabAt[]): Project {
  const step = project.steps.find((j) => j.id === stepId);
  if (!step || tabsWay(step.task) !== "hand") return project;
  return { ...project, steps: project.steps.map((j) => (j.id === stepId ? { ...j, task: withPlaces(j.task, tabsAt, placesOf(j.task).tabsFree) } : j)) };
}

/** "Start from the even ones" as last pressed: on which step, its tabs set which way, whether it is still working, and why it failed. */
export interface EvenPress {
  stepId: string;
  way: TabsWay;
  busy: boolean;
  failed?: string;
}

/** What of the last press of "Start from the even ones" shows on a step as its tabs are set now: nothing once either has changed. */
export function evenShown(press: EvenPress | null, stepId: string, way: TabsWay): { busy: boolean; failed: string | null } {
  if (!press || press.stepId !== stepId || press.way !== way) return { busy: false, failed: null };
  return { busy: press.busy, failed: press.failed ?? null };
}

/** What "Start from the even ones" came to: the places to put, or why there are none, in a short line. */
export type EvenStart = { tabsAt: TabAt[] } | { failed: string };

/**
 * "Start from the even ones": the tabs the step gets evenly, kept off its edges kept free, as places to put by hand. They are the
 * core's: the step is built, by `build`, as it would be evenly, and each tab it leaves is put at the nearest point of an outline.
 */
export async function startFromEven(
  project: Project,
  step: Step,
  build: (project: Project, stepId: string, part: "pocket" | "plug") => Promise<{ built: { tabs?: BuiltTab[] } }>,
): Promise<EvenStart> {
  if (!project.design || !takesPlaces(step.task)) return { failed: "No outlines to place on." };
  let tabs: BuiltTab[];
  try {
    tabs = (await build(asEvenly(project, step.id), step.id, tabbedPart(step.task))).built.tabs ?? [];
  } catch (e) {
    // The core's first reason, such as a tool too short for the cut: what to mend is in it.
    const reason = (e instanceof Error ? e.message : String(e ?? "")).split("\n")[0].trim();
    return { failed: reason ? `Could not work them out: ${reason}` : "Could not work them out." };
  }
  const tabsAt = placesOfTabs(project.design, step, tabs);
  return tabsAt.length > 0 ? { tabsAt } : { failed: "Evenly leaves no tabs." };
}
