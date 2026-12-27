// Moving, resizing, turning, mirroring, copying and deleting shapes of the
// drawing. Pure functions over the design, in the design's own (unscaled)
// millimetres.
//
// A drawing made of outlines is stored as the areas between them: a plate
// with a circle drawn on it is the plate with a hole, and the disc that fills
// the hole. To the user these are two outlines, one inside the other, and
// each is selected and changed by itself. So the functions here act on the
// outlines they are given and on nothing else, and keep the stored areas in
// step: the hole an outline fills in the shape around it moves with it, and
// is closed when the outline is deleted or leaves. What lies inside an
// outline and is not given with it stays where it is, and gets its hole in
// whatever is around it afterwards. Outlines given together move together.
// A shape that lies wholly over another with no hole for it, as an offset
// and its original do, stays so while it is moved about inside it.
//
// All of this holds within a layer. Shapes on different layers lie on top of
// each other whole: neither is a hole in the other, whatever lies inside what.
//
// A model's shapes (`feature`) are written from the model, on a layer of
// their part's own, and are never changed by hand: nothing here changes,
// copies or deletes one or moves it by itself, and none is a hole in another
// or has one cut into it, since a part's layer holds areas inside areas by
// design. Only fitting the board (`trimBoard`) moves a part, and its shapes
// are carried with it. A model's shape whose part is no longer in the
// drawing, which a file may hold, belongs to nothing that writes it: it is
// taken as a drawn one.

import type { Design, DesignRegion, PlacedModel, Project, Ring } from "../core/types";
// `features.ts` takes from this file too; neither calls the other while it loads.
import { carried } from "../model/features";

type Point = [number, number];
/** Left, bottom, right, top. */
export type Box = [number, number, number, number];

/** The id of the layer a shape is on. */
const on = (region: DesignRegion): number => region.layer ?? 0;

/**
 * Tells the shapes of the drawing's parts: a model's shape whose part is in the drawing, which nothing here changes. One whose part
 * is gone is not: it is taken as drawn.
 */
export function heldByPart(design: Pick<Design, "models">): (region: Pick<DesignRegion, "feature">) => boolean {
  const parts = new Set((design.models ?? []).map((model) => model.id));
  return (region) => region.feature !== undefined && parts.has(region.feature.model);
}

function ringBox(ring: Ring): Box {
  let box: Box = [Infinity, Infinity, -Infinity, -Infinity];
  for (const [x, y] of ring) box = [Math.min(box[0], x), Math.min(box[1], y), Math.max(box[2], x), Math.max(box[3], y)];
  return box;
}

export function boxOf(regions: DesignRegion[]): Box | null {
  let box: Box | null = null;
  for (const region of regions) {
    const b = ringBox(region.outer);
    box = box ? [Math.min(box[0], b[0]), Math.min(box[1], b[1]), Math.max(box[2], b[2]), Math.max(box[3], b[3])] : b;
  }
  return box;
}

function signedArea(ring: Ring): number {
  let sum = 0;
  for (let i = 0; i < ring.length; i++) {
    const [x0, y0] = ring[i];
    const [x1, y1] = ring[(i + 1) % ring.length];
    sum += x0 * y1 - x1 * y0;
  }
  return sum / 2;
}

function inRing(p: Point, ring: Ring): boolean {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i];
    const [xj, yj] = ring[j];
    if (yi > p[1] !== yj > p[1] && p[0] < ((xj - xi) * (p[1] - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

function distanceToRing(p: Point, ring: Ring): number {
  let best = Infinity;
  for (let i = 0; i < ring.length; i++) {
    const a = ring[i];
    const b = ring[(i + 1) % ring.length];
    const dx = b[0] - a[0];
    const dy = b[1] - a[1];
    const len2 = dx * dx + dy * dy;
    const t = len2 > 0 ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2)) : 0;
    best = Math.min(best, Math.hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy));
  }
  return best;
}

/** How far inside a shape's material a point has to be before it counts as inside, mm. */
const INSIDE = 0.01;

/** True when the point lies in the shape's area, clear of its edges. */
function inArea(p: Point, region: DesignRegion): boolean {
  if (!inRing(p, region.outer) || distanceToRing(p, region.outer) < INSIDE) return false;
  return !region.holes.some((h) => inRing(p, h) || distanceToRing(p, h) < INSIDE);
}

/** How closely a shape's outline must match a hole to count as filling it, mm. */
const MATCH = 1e-3;

/** True when `outer` is the outline of `hole`: the shape fills that hole. */
function fills(outer: Ring, hole: Ring): boolean {
  const a = ringBox(outer);
  const b = ringBox(hole);
  if (a.some((v, i) => Math.abs(v - b[i]) > MATCH)) return false;
  const area = Math.abs(signedArea(outer));
  return Math.abs(area - Math.abs(signedArea(hole))) <= MATCH * (1 + Math.sqrt(area));
}

interface Links {
  /** The shape around each shape, and which of its holes the shape fills. */
  parent: Map<number, { id: number; hole: number }>;
  children: Map<number, number[]>;
}

const linkCache = new WeakMap<Design, Links>();

function links(design: Design): Links {
  const cached = linkCache.get(design);
  if (cached) return cached;
  const parent = new Map<number, { id: number; hole: number }>();
  const children = new Map<number, number[]>();
  const fixed = heldByPart(design);
  const boxes = design.regions.map((r) => ringBox(r.outer));
  design.regions.forEach((around, i) => {
    if (fixed(around)) return;
    around.holes.forEach((hole, h) => {
      const hb = ringBox(hole);
      design.regions.forEach((inner, k) => {
        // An open line fills no hole: it has no area.
        if (k === i || inner.open || fixed(inner) || parent.has(inner.id) || on(inner) !== on(around)) return;
        if (Math.abs(boxes[k][0] - hb[0]) > MATCH || Math.abs(boxes[k][2] - hb[2]) > MATCH) return;
        if (!fills(inner.outer, hole)) return;
        parent.set(inner.id, { id: around.id, hole: h });
        children.set(around.id, [...(children.get(around.id) ?? []), inner.id]);
      });
    });
  });
  const out = { parent, children };
  linkCache.set(design, out);
  return out;
}

/** For each hole of a shape, the id of the shape that fills it, or undefined for a hole none fills. */
export function holeFillers(design: Design, id: number): (number | undefined)[] {
  const region = design.regions.find((r) => r.id === id);
  if (!region) return [];
  const out: (number | undefined)[] = region.holes.map(() => undefined);
  for (const [inner, link] of links(design).parent) if (link.id === id) out[link.hole] = inner;
  return out;
}

/** The shapes with everything that lies inside them, each once. Nothing is selected this way; it tells what fills what. */
export function withInside(design: Design, ids: number[]): number[] {
  const { children } = links(design);
  const known = new Set(design.regions.map((r) => r.id));
  const out = new Set<number>();
  const visit = (id: number) => {
    if (out.has(id) || !known.has(id)) return;
    out.add(id);
    for (const child of children.get(id) ?? []) visit(child);
  };
  ids.forEach(visit);
  return [...out];
}

/** The whole part a shape belongs to: the outermost outline around it and everything inside that. */
export function partOf(design: Design, id: number): number[] {
  const { parent } = links(design);
  let top = id;
  for (let guard = 0; guard < 1000 && parent.has(top); guard++) top = parent.get(top)!.id;
  return withInside(design, [top]);
}

/** Of a set of shapes, those whose surrounding shape is not in the set. */
function tops(design: Design, chosen: Set<number>): number[] {
  const { parent } = links(design);
  return [...chosen].filter((id) => !chosen.has(parent.get(id)?.id ?? -1));
}

/** The outlines an action is for: the ones named that are in the drawing and are not a model's, each once. */
function pick(design: Design, ids: number[]): Set<number> {
  const fixed = heldByPart(design);
  const known = new Set(design.regions.filter((r) => !fixed(r)).map((r) => r.id));
  return new Set(ids.filter((id) => known.has(id)));
}

/**
 * Lets go of what lies inside the chosen shapes and is not chosen itself:
 * the holes those shapes fill are closed, and their ids returned as `left`.
 */
function release(design: Design, chosen: Set<number>): { design: Design; left: number[] } {
  const { parent } = links(design);
  const drop = new Map<number, Set<number>>();
  const left: number[] = [];
  for (const [inner, link] of parent) {
    if (!chosen.has(link.id) || chosen.has(inner)) continue;
    drop.set(link.id, (drop.get(link.id) ?? new Set()).add(link.hole));
    left.push(inner);
  }
  if (left.length === 0) return { design, left };
  return {
    design: { ...design, regions: design.regions.map((r) => (drop.has(r.id) ? { ...r, holes: r.holes.filter((_, h) => !drop.get(r.id)!.has(h)) } : r)) },
    left,
  };
}

/** Cuts the holes again for shapes that were let go of, into whatever each now lies wholly inside. */
function settle(design: Design, left: number[]): Design {
  return left.length > 0 ? openHoles(design, left, new Set(left)) : design;
}

/** Closes the holes that the outermost of the chosen shapes fill in the shapes around them. */
function closeHoles(design: Design, chosen: Set<number>): Design {
  const { parent } = links(design);
  const drop = new Map<number, Set<number>>();
  for (const id of tops(design, chosen)) {
    const link = parent.get(id);
    if (!link) continue;
    drop.set(link.id, (drop.get(link.id) ?? new Set()).add(link.hole));
  }
  if (drop.size === 0) return design;
  return {
    ...design,
    regions: design.regions.map((r) => (drop.has(r.id) ? { ...r, holes: r.holes.filter((_, h) => !drop.get(r.id)!.has(h)) } : r)),
  };
}

/** True when `shape` lies wholly in the material of `around` and swallows none of its holes: where a hole would be cut for it. */
function fitsIn(shape: DesignRegion, around: DesignRegion): boolean {
  const box = ringBox(shape.outer);
  const b = ringBox(around.outer);
  if (box[0] < b[0] || box[1] < b[1] || box[2] > b[2] || box[3] > b[3]) return false;
  if (!shape.outer.every((p) => inArea(p, around))) return false;
  return !around.holes.some((h) => h.some((p) => inRing(p, shape.outer)));
}

/**
 * For each of the chosen shapes, the shapes of its layer it lies wholly over
 * with no hole cut for it, as an offset lies over its original and the
 * original under an offset outwards. Moved, turned, resized or mirrored, a
 * shape cuts no hole into one of these: it lay over it whole before, and
 * stays so while it stays inside.
 */
function lyingOver(design: Design, chosen: Set<number>): Map<number, Set<number>> {
  const fixed = heldByPart(design);
  const out = new Map<number, Set<number>>();
  for (const shape of design.regions) {
    if (!chosen.has(shape.id) || shape.open || fixed(shape)) continue;
    for (const around of design.regions) {
      if (around.id === shape.id || around.open || fixed(around) || chosen.has(around.id) || on(around) !== on(shape)) continue;
      if (fitsIn(shape, around)) out.set(shape.id, (out.get(shape.id) ?? new Set()).add(around.id));
    }
  }
  return out;
}

/**
 * Cuts a hole for each of the given shapes into the shape of its layer it
 * now lies wholly inside, if there is one. A shape that only partly covers
 * another is left as it is: shapes may lie on top of each other. With
 * `into`, only those shapes are looked at for the one around; `over` names,
 * for a shape, those it is cut into none of.
 */
function openHoles(design: Design, moved: number[], chosen: Set<number>, into?: Set<number>, over?: Map<number, Set<number>>): Design {
  const fixed = heldByPart(design);
  let regions = design.regions;
  for (const id of moved) {
    const shape = regions.find((r) => r.id === id);
    // An open line cuts no hole, and none is cut into it; nor a model's shape.
    if (!shape || shape.open || fixed(shape)) continue;
    let best: DesignRegion | null = null;
    for (const around of regions) {
      if (around.open || fixed(around) || chosen.has(around.id) || on(around) !== on(shape) || (into && !into.has(around.id))) continue;
      if (over?.get(id)?.has(around.id)) continue;
      // Every point of the outline in the other's material, and none of the
      // other's holes swallowed.
      if (!fitsIn(shape, around)) continue;
      if (!best || Math.abs(signedArea(around.outer)) < Math.abs(signedArea(best.outer))) best = around;
    }
    if (!best) continue;
    const target = best.id;
    // Holes run clockwise, outlines counter-clockwise.
    const hole = [...shape.outer].reverse();
    regions = regions.map((r) => (r.id === target ? { ...r, holes: [...r.holes, hole] } : r));
  }
  return regions === design.regions ? design : { ...design, regions };
}

function chosenBox(design: Design, chosen: Set<number>): Box | null {
  return boxOf(design.regions.filter((r) => chosen.has(r.id)));
}

/**
 * Applies `f` to the chosen outlines. `flips` says that `f` mirrors. The
 * shapes may end up anywhere, on the stock or outside it.
 */
function transform(design: Design, ids: number[], f: (p: Point) => Point, flips: boolean): Design {
  const chosen = pick(design, ids);
  if (chosen.size === 0) return design;
  const over = lyingOver(design, chosen);
  const freed = release(design, chosen);
  const moved = tops(freed.design, chosen);
  const closed = closeHoles(freed.design, chosen);

  const mapped = (g: (p: Point) => Point, rings: DesignRegion[]) =>
    rings.map((r) => {
      if (!chosen.has(r.id)) return r;
      const ring = (points: Ring): Ring => {
        const out = points.map((p) => g(p as Point));
        // A mirrored ring runs the other way round; put it back. A line has no way round.
        return flips && !r.open ? out.reverse() : out;
      };
      return { ...r, outer: ring(r.outer), holes: r.holes.map(ring) };
    });
  const regions = mapped(f, closed.regions);
  return settle(openHoles({ ...closed, regions }, moved, chosen, undefined, over), freed.left);
}

export function moveShapes(design: Design, ids: number[], dx: number, dy: number): Design {
  if ((dx === 0 && dy === 0) || ids.length === 0) return design;
  return transform(design, ids, ([x, y]) => [x + dx, y + dy], false);
}

/** Scales the shapes by `factor`, keeping the corner `anchor` of their box where it is. */
export function scaleShapes(design: Design, ids: number[], factor: number, anchor: "left" | "right"): Design {
  return stretchShapes(design, ids, factor, factor, [anchor === "left" ? 0 : 1, 0]);
}

/**
 * Stretches the shapes by `fx` across and `fy` up. `anchor` says which point
 * of their box stays where it is, as fractions of the box from its left and
 * bottom: [0, 0] the bottom-left corner, [0.5, 0.5] the middle, [1, 1] the
 * top-right corner.
 */
export function stretchShapes(design: Design, ids: number[], fx: number, fy: number, anchor: [number, number]): Design {
  const box = chosenBox(design, pick(design, ids));
  if (!box || !(fx > 0) || !(fy > 0) || !Number.isFinite(fx) || !Number.isFinite(fy) || (fx === 1 && fy === 1)) return design;
  const ax = box[0] + anchor[0] * (box[2] - box[0]);
  const ay = box[1] + anchor[1] * (box[3] - box[1]);
  return transform(design, ids, ([x, y]) => [ax + (x - ax) * fx, ay + (y - ay) * fy], false);
}

/** Mirrors the shapes in place: left to right ("x") or top to bottom ("y"). */
export function mirrorShapes(design: Design, ids: number[], axis: "x" | "y"): Design {
  const box = chosenBox(design, pick(design, ids));
  if (!box) return design;
  return transform(design, ids, ([x, y]) => (axis === "x" ? [box[0] + box[2] - x, y] : [x, box[1] + box[3] - y]), true);
}

/** Turns the shapes counter-clockwise by `degrees` about the middle of their box. */
export function rotateShapes(design: Design, ids: number[], degrees: number): Design {
  const box = chosenBox(design, pick(design, ids));
  if (!box || !Number.isFinite(degrees) || degrees % 360 === 0) return design;
  const cx = (box[0] + box[2]) / 2;
  const cy = (box[1] + box[3]) / 2;
  // Quarter turns are exact, so that a square stays square to the last digit.
  const quarter = ((Math.round(degrees / 90) % 4) + 4) % 4;
  const exact = degrees % 90 === 0;
  const cos = exact ? [1, 0, -1, 0][quarter] : Math.cos((degrees * Math.PI) / 180);
  const sin = exact ? [0, 1, 0, -1][quarter] : Math.sin((degrees * Math.PI) / 180);
  return transform(design, ids, ([x, y]) => [cx + (x - cx) * cos - (y - cy) * sin, cy + (x - cx) * sin + (y - cy) * cos], false);
}

/** Puts the middle of the shapes on the middle of the board, across ("x") or up ("y"). */
export function centreShapes(design: Design, ids: number[], axis: "x" | "y"): Design {
  const box = chosenBox(design, pick(design, ids));
  if (!box) return design;
  const dx = axis === "x" ? design.width / 2 - (box[0] + box[2]) / 2 : 0;
  const dy = axis === "y" ? design.height / 2 - (box[1] + box[3]) / 2 : 0;
  return moveShapes(design, ids, dx, dy);
}

/** The steps without the shapes that are gone; a step that loses all its shapes goes too. */
export function stepsWithout(steps: Project["steps"], gone: Set<number>): Project["steps"] {
  return steps.flatMap((step) => {
    if (!step.regionIds.some((id) => gone.has(id))) return [step];
    const regionIds = step.regionIds.filter((id) => !gone.has(id));
    return regionIds.length > 0 ? [{ ...step, regionIds }] : [];
  });
}

/**
 * Removes the shapes from the drawing and from the inlays that used them.
 * The holes they filled are closed. What was inside one stays, as a hole in
 * whatever is now around it. An inlay left without shapes is removed too.
 */
export function removeShapes(project: Project, ids: number[]): Project {
  if (!project.design) return project;
  const gone = pick(project.design, ids);
  if (gone.size === 0) return project;
  const { left } = release(project.design, gone);
  const closed = closeHoles(project.design, gone);
  return {
    ...project,
    design: settle({ ...closed, regions: closed.regions.filter((r) => !gone.has(r.id)) }, left),
    steps: stepsWithout(project.steps, gone),
  };
}

/** The inlays that would lose all their shapes if these were removed. */
export function emptiedSteps(project: Project, ids: number[]): string[] {
  if (!project.design) return [];
  const gone = pick(project.design, ids);
  return project.steps.filter((j) => j.regionIds.length > 0 && j.regionIds.every((id) => gone.has(id))).map((j) => j.name);
}

/** Removes every shape but these, then fits the board to them. */
export function keepOnly(project: Project, ids: number[], margin: number): Project {
  if (!project.design) return project;
  const kept = pick(project.design, ids);
  if (kept.size === 0) return project;
  // A model's shapes stay with their part.
  const fixed = heldByPart(project.design);
  const others = project.design.regions.filter((r) => !kept.has(r.id) && !fixed(r)).map((r) => r.id);
  const gone = new Set(others);
  // A kept outline loses the holes of what was inside it and is not kept.
  const design = { ...project.design, regions: release(project.design, kept).design.regions.filter((r) => kept.has(r.id) || fixed(r)) };
  return {
    ...project,
    design: trimBoard(design, margin),
    steps: stepsWithout(project.steps, gone),
  };
}

/**
 * Copies the shapes and puts the copy `gap` to the right of the originals.
 * Returns the new design and the copies' ids. A copy has no holes for what
 * lies inside its original and was not copied with it.
 */
export function duplicateShapes(design: Design, ids: number[], gap: number): { design: Design; ids: number[] } {
  const chosen = pick(design, ids);
  const box = chosenBox(design, chosen);
  if (!box) return { design, ids: [] };
  let next = design.regions.reduce((max, r) => Math.max(max, r.id), -1) + 1;
  const dx = box[2] - box[0] + gap;
  const shift = (ring: Ring): Ring => ring.map(([x, y]) => [x + dx, y]);
  // A copy is a drawn shape, whatever it was copied from.
  const copies = release(design, chosen)
    .design.regions.filter((r) => chosen.has(r.id))
    .map(({ feature: _model, ...r }) => ({ ...r, id: next++, outer: shift(r.outer), holes: r.holes.map(shift) }));
  const copied = new Set(copies.map((c) => c.id));
  const added = { ...design, regions: [...design.regions, ...copies] };
  return { design: openHoles(added, tops(added, copied), copied), ids: [...copied] };
}

/** A piece of an offset, as the core gives it: an outline and its holes. */
export interface OffsetPiece {
  outer: Ring;
  holes: Ring[];
}

/**
 * Adds what an offset made as new shapes: `pieces` holds, for each shape of
 * `from` in turn, the pieces the core made of it. Each piece is a drawn
 * shape that belongs to no inlay, on `layer`, the layer drawn on, whatever
 * layer its original is on; one from a model's shape does not follow the
 * part. A part's layer takes nothing drawn: given one, nothing is added. The
 * new shapes lie over what is there: no hole is cut for them and none in
 * them, so the originals and every other shape stay as they were. Gives the
 * design, each new shape with the one it came from, and the shapes of which
 * nothing was left.
 */
export function addOffsets(
  design: Design,
  from: number[],
  pieces: OffsetPiece[][],
  layer: number,
): { design: Design; made: { id: number; from: number }[]; vanished: number[] } {
  if (partsLayer(design, layer)) return { design, made: [], vanished: [] };
  let next = design.regions.reduce((max, r) => Math.max(max, r.id), -1) + 1;
  const made: { id: number; from: number }[] = [];
  const vanished: number[] = [];
  const added: DesignRegion[] = [];
  from.forEach((id, i) => {
    const source = design.regions.find((r) => r.id === id);
    const each = pieces[i] ?? [];
    if (!source || each.length === 0) {
      if (source) vanished.push(id);
      return;
    }
    for (const piece of each) {
      // Outlines run counter-clockwise, holes clockwise.
      const outer = signedArea(piece.outer) < 0 ? [...piece.outer].reverse() : piece.outer;
      const holes = piece.holes.map((h) => (signedArea(h) > 0 ? [...h].reverse() : h));
      added.push({ id: next, ...(layer !== 0 ? { layer } : {}), outer, holes });
      made.push({ id: next++, from: id });
    }
  });
  return { design: added.length > 0 ? { ...design, regions: [...design.regions, ...added] } : design, made, vanished };
}

/**
 * Adds an outline drawn in the app as a new shape, and returns its id.
 *
 * It joins the drawing as an outline does anywhere here: lying wholly inside
 * another shape of its layer it becomes a hole in that shape, and a part of
 * its layer that lies wholly inside it becomes a hole in it. An outline that
 * only partly covers another is left as it is: shapes may lie on top of each
 * other. `layer` is the id of the layer it goes on.
 */
export function addShape(design: Design, outline: Ring, layer = 0): { design: Design; id: number } {
  // Nothing is drawn on a part's layer: refused, with no id.
  if (partsLayer(design, layer)) return { design, id: -1 };
  const id = design.regions.reduce((max, r) => Math.max(max, r.id), -1) + 1;
  const outer = signedArea(outline) < 0 ? [...outline].reverse() : outline;
  const box = ringBox(outer);
  const { parent } = links(design);
  const fixed = heldByPart(design);
  const holes = design.regions
    .filter((r) => {
      if (r.open || fixed(r) || parent.has(r.id) || on(r) !== layer) return false;
      const b = ringBox(r.outer);
      if (b[0] < box[0] || b[1] < box[1] || b[2] > box[2] || b[3] > box[3]) return false;
      return r.outer.every((p) => inRing(p as Point, outer) && distanceToRing(p as Point, outer) >= INSIDE);
    })
    .map((r) => [...r.outer].reverse());
  const chosen = new Set([id]);
  const added = { ...design, regions: [...design.regions, { id, ...(layer !== 0 ? { layer } : {}), outer, holes }] };
  return { design: openHoles(added, [id], chosen), id };
}

/**
 * Adds an open line drawn in the app, its points from one end to the other,
 * and returns its id. A line has no inside: it is no hole in what lies round
 * it, and nothing is a hole in it.
 */
export function addLine(design: Design, points: Ring, layer = 0): { design: Design; id: number } {
  if (partsLayer(design, layer)) return { design, id: -1 };
  const id = design.regions.reduce((max, r) => Math.max(max, r.id), -1) + 1;
  return { design: { ...design, regions: [...design.regions, { id, ...(layer !== 0 ? { layer } : {}), outer: points, holes: [], open: true }] }, id };
}

/** True for the layer of a part that is in the drawing: it holds that part's shapes and nothing else. */
export function partsLayer(design: Pick<Design, "layers" | "models">, layer: number): boolean {
  const model = design.layers?.find((l) => l.id === layer)?.model;
  return model !== undefined && (design.models ?? []).some((m) => m.id === model);
}

/** The open lines among the shapes. */
export function linesOf(design: Design, ids?: number[]): number[] {
  return design.regions.filter((r) => r.open && (!ids || ids.includes(r.id))).map((r) => r.id);
}

/** The open lines a step names that it cannot take: all of them, unless it is a contour, which runs along them. */
export function linesRefused(design: Design | null, step: { regionIds: number[]; task: { type: string } }): number[] {
  return design && step.task.type !== "contour" ? linesOf(design, step.regionIds) : [];
}

/** Of the shapes chosen, those a new step of this type starts with: a contour all of them, any other step all but the open lines. */
export function shapesFor(design: Design | null, type: string, ids: number[]): number[] {
  const lines = new Set(linesRefused(design, { regionIds: ids, task: { type } }));
  return ids.filter((id) => !lines.has(id));
}

/** The open lines of the drawing that no step runs along. */
export function unusedLines(project: Project): number[] {
  if (!project.design) return [];
  const used = new Set(project.steps.flatMap((step) => step.regionIds));
  return linesOf(project.design).filter((id) => !used.has(id));
}

/**
 * Puts the shapes on another layer, where they lie. The holes they filled on
 * their old layers are closed. On the new one each becomes a hole in the
 * shape it lies wholly inside, and what lies wholly inside it there becomes a
 * hole in it. What was inside one and is not moved with it stays on its
 * layer, as a hole in whatever is around it there.
 */
export function moveToLayer(design: Design, ids: number[], layer: number): Design {
  // A part's layer holds its part's shapes and nothing else.
  if (partsLayer(design, layer)) return design;
  const all = pick(design, ids);
  const chosen = new Set(design.regions.filter((r) => all.has(r.id) && on(r) !== layer).map((r) => r.id));
  if (chosen.size === 0) return design;
  const freed = release(design, chosen);
  const closed = closeHoles(freed.design, chosen);
  let out: Design = { ...closed, regions: closed.regions.map((r) => (chosen.has(r.id) ? { ...r, layer } : r)) };
  // Shapes of the layer that fill no hole yet.
  const loose = (d: Design, of: (r: DesignRegion) => boolean) => d.regions.filter((r) => on(r) === layer && of(r) && !links(d).parent.has(r.id)).map((r) => r.id);
  // The moved ones, into whatever of the layer is around them, moved or not.
  out = openHoles(out, loose(out, (r) => chosen.has(r.id)), new Set());
  // What was on the layer already, into the moved shapes it lies inside.
  out = openHoles(out, loose(out, (r) => !chosen.has(r.id)), new Set(), chosen);
  return settle(out, freed.left);
}

/** The box round a placed model's own box, turned as the part is: what the core's `PlacedModel::bounds` gives. */
export function modelBox(model: PlacedModel): Box {
  const turn = ((model.turn ?? 0) * Math.PI) / 180;
  const [sin, cos] = [Math.abs(Math.sin(turn)), Math.abs(Math.cos(turn))];
  const [x, y] = model.at;
  return [x, y, x + model.size[0] * cos + model.size[1] * sin, y + model.size[0] * sin + model.size[1] * cos];
}

/**
 * Makes the page the extent of the shapes and the placed models plus `margin` on every side, or as `ends` says along X: its own
 * margin at the page's low and high end, and with `keepY` the page as deep as it is and nothing moved across it. What lies on the page moves with it. A
 * part counts by its box: its open areas, which run past it into the waste, do not make the page larger. A part's shapes go with it as
 * with any other move of the part (`carried`): the levels an outline keeps too, and an edge's shapes along that edge's own page. What
 * the change of the page's size then does to them is the reducer's (`withStockCarried`).
 */
export function trimBoard(design: Design, margin: number, ends?: { left: number; right: number; keepY?: boolean }): Design {
  const fixed = heldByPart(design);
  let box = boxOf(design.regions.filter((r) => !fixed(r)));
  for (const model of design.models ?? []) {
    const b = modelBox(model);
    box = box ? [Math.min(box[0], b[0]), Math.min(box[1], b[1]), Math.max(box[2], b[2]), Math.max(box[3], b[3])] : b;
  }
  if (!box) return design;
  const [left, right] = [ends?.left ?? margin, ends?.right ?? margin];
  const dx = left - box[0];
  const dy = ends?.keepY ? 0 : margin - box[1];
  const shift = (ring: Ring): Ring => ring.map(([x, y]) => [x + dx, y + dy]);
  let out: Design = {
    ...design,
    width: box[2] - box[0] + left + right,
    height: ends?.keepY ? design.height : box[3] - box[1] + 2 * margin,
    regions: design.regions.map((r) => (fixed(r) ? r : { ...r, outer: shift(r.outer), holes: r.holes.map(shift) })),
  };
  // A model lies where the shapes do: it moves as they do, or the part would shift in the stock.
  for (const [i, model] of (design.models ?? []).entries()) {
    const moved: PlacedModel = { ...model, at: [model.at[0] + dx, model.at[1] + dy] };
    out = carried({ ...out, models: out.models!.map((m, k) => (k === i ? moved : m)) }, model, moved);
  }
  return out;
}

/** The shapes whose outlines lie wholly inside a box given in the design's millimetres. */
export function shapesInBox(design: Design, box: Box): number[] {
  return design.regions
    .filter((r) => {
      const b = ringBox(r.outer);
      return b[0] >= box[0] && b[1] >= box[1] && b[2] <= box[2] && b[3] <= box[3];
    })
    .map((r) => r.id);
}

export interface Placed {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The selection's box as it lies on the board: left, bottom, width, height, in board millimetres. */
export function placedBox(design: Design, ids: number[]): Placed | null {
  const box = chosenBox(design, pick(design, ids));
  if (!box) return null;
  const s = design.scale;
  return {
    x: (design.mirror ? design.width - box[2] : box[0]) * s,
    y: box[1] * s,
    width: (box[2] - box[0]) * s,
    height: (box[3] - box[1]) * s,
  };
}

/** Moves the shapes by a distance given on the board, where the drawing may be scaled and mirrored. */
export function moveOnBoard(design: Design, ids: number[], dx: number, dy: number): Design {
  return moveShapes(design, ids, ((design.mirror ? -1 : 1) * dx) / design.scale, dy / design.scale);
}

/** Scales the shapes, keeping their bottom-left corner on the board where it is. */
export function scaleOnBoard(design: Design, ids: number[], factor: number): Design {
  return scaleShapes(design, ids, factor, design.mirror ? "right" : "left");
}

/** Stretches the shapes as seen on the board; `anchor` is counted from the left and bottom of their box there. */
export function stretchOnBoard(design: Design, ids: number[], fx: number, fy: number, anchor: [number, number]): Design {
  return stretchShapes(design, ids, fx, fy, [design.mirror ? 1 - anchor[0] : anchor[0], anchor[1]]);
}

/** Turns the shapes as seen on the board, counter-clockwise. */
export function rotateOnBoard(design: Design, ids: number[], degrees: number): Design {
  return rotateShapes(design, ids, design.mirror ? -degrees : degrees);
}

/** Mirrors the shapes as seen on the board. */
export const mirrorOnBoard = mirrorShapes;

/** Centres the shapes on the board. */
export const centreOnBoard = centreShapes;
