// How the shapes of a step tied to a part (its depths from the part) look in the Design tab's drawing and in 3D: which are cut and
// which have nothing to cut, the plain colour of the part, where a number tag goes, and which shapes get a cap at their top in 3D to
// be seen from above. Free of the window, the view and the core, so that it can be tested.

import type { Design, DesignRegion, Feature, Ring, ShapeCut, Step } from "../core/types";
import coreValues from "../core/core-values.json";
import { deltaE, isHexColour } from "../util/colour";
import { isPlainEdge, isSlope } from "./features";
import { faceOfKey, ofShown, shownAngle, type ShownFace } from "./shapeFaces";
import { alongOf, lineMiddle, stretchPoints } from "./stretch";
import { pointedWhole, targetShapes, type Target } from "./levels";

/** How a shape of a tied step is drawn: not picked, picked and cut, picked with nothing to cut, or pointed at (which wins). */
export type Look = "plain" | "cut" | "nothing" | "pointed";

/** What the core says of a step's cuts, as far as this needs it. */
export type CutsSaid = { cuts: Pick<ShapeCut, "shape" | "nothingToCut">[] } | { refused: string[] } | { failed: string } | null;

/** The shapes the core says have nothing to cut. */
export function nothingShapes(answer: CutsSaid): ReadonlySet<number> {
  return answer && "cuts" in answer ? new Set(answer.cuts.filter((cut) => cut.nothingToCut).map((cut) => cut.shape)) : NO_SHAPES;
}
const NO_SHAPES: ReadonlySet<number> = new Set();

/** How a shape is drawn: pointed at wins; a picked shape that has nothing to cut is not drawn as one that is cut. */
export function shapeLook(shape: { picked: boolean; pointed: boolean; nothing: boolean }): Look {
  if (shape.pointed) return "pointed";
  if (!shape.picked) return "plain";
  return shape.nothing ? "nothing" : "cut";
}

/**
 * The class a shape of the drawing takes while a step tied to the part is open: ` tied` for a shape of the step, or one pointed at
 * whole that is not yet of it (as at the button that adds the shapes alike to a picked one), so that it is lit as a shape of the
 * step is; with ` nothing` for a shape of the step that has nothing to cut. Nothing for any other shape.
 */
export function tiedClass(shape: { inStep: boolean; pointed: boolean; nothing: boolean }): string {
  if (shape.inStep) return ` tied${shape.nothing ? " nothing" : ""}`;
  return shape.pointed ? " tied" : "";
}

/**
 * The class a part's slope (kind `surface`) takes in the drawing, ` slope`, over whatever else it is: it is drawn hatched, so that it
 * is told from a flat area, and lit as any shape is when picked or pointed at, still hatched. Nothing for any other shape.
 */
export const slopeClass = (feature: Pick<Feature, "kind"> | undefined): string => (isSlope(feature) ? " slope" : "");

/**
 * The area a shape of the drawing is drawn by, the largest first so that one inside another is drawn over it and takes the click: its
 * outer ring's, `area`; but a slope's never more than a hair under its part's outline's (`outlines`, by part), which it lies on, so
 * that a slope as large as the part seen from above, a dome's, is drawn over the outline and is clicked, not the outline.
 */
export function drawnArea(area: number, feature: Pick<Feature, "kind" | "model"> | undefined, outlines: ReadonlyMap<number, number>): number {
  const outline = feature && isSlope(feature) ? outlines.get(feature.model) : undefined;
  return outline === undefined ? area : Math.min(area, outline * (1 - 1e-6));
}

/** How far apart the hatch's lines over a slope are on the screen, CSS pixels. */
export const HATCH_PIXELS = 6;

/** How far apart the hatch's lines are in the drawing's own units, `pixel` of them to a CSS pixel: the same on the screen at any zoom. */
export const hatchSpacing = (pixel: number): number => HATCH_PIXELS * (pixel > 0 && Number.isFinite(pixel) ? pixel : 1);

/** Whether a shape's tag is lit: the shape, or a level of it, pointed at, or the shape among several pointed at whole. */
export const tagHot = (hovered: Target | null | undefined, shape: number): boolean => hovered?.shape === shape || pointedWhole(hovered, shape);

/** The shapes tagged with their numbers: the open step's, in its order, then those pointed at whole that it has not yet. */
export function taggedShapes(stepShapes: readonly number[], hovered: Target | null | undefined): number[] {
  return [...stepShapes, ...targetShapes(hovered).filter((id) => !stepShapes.includes(id))];
}

/** The plain colour of a part in 3D on the page's light and dark themes: a neutral grey, so that picked blue stands out from it. */
export const PART_GREY = { light: "#b4b9c1", dark: "#6b727d" } as const;
/** What stands in for it on a stock too near its grey: a dark grey, a light one, a mid one. */
export const PART_STAND_INS = ["#4a4f58", "#e6e9ee", "#8e949d"] as const;
/** How far the part's colour is from the stock's at least, as ΔE in Lab, where a colour that far is to be had. */
export const PART_APART = 14;

/** The part's plain colour over a stock of `stock`: `grey`, or the first stand-in far enough from the stock; the farthest where none is. */
export function partColour(grey: string, stock: string): string {
  const candidates = [grey, ...PART_STAND_INS];
  const far = candidates.find((c) => deltaE(c, stock) >= PART_APART);
  if (far !== undefined) return far;
  return candidates.reduce((best, c) => (deltaE(c, stock) > deltaE(best, stock) ? c : best));
}

/** How far a point lies from a ring's edge, in its own units. */
function fromEdge(ring: Ring, x: number, y: number): number {
  let best = Infinity;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [ax, ay] = ring[j];
    const [bx, by] = ring[i];
    const [dx, dy] = [bx - ax, by - ay];
    const length = dx * dx + dy * dy;
    const t = length === 0 ? 0 : Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / length));
    best = Math.min(best, Math.hypot(x - ax - t * dx, y - ay - t * dy));
  }
  return best;
}
function within(ring: Ring, x: number, y: number): boolean {
  let in_ = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i];
    const [xj, yj] = ring[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) in_ = !in_;
  }
  return in_;
}

/** The most points of a ring that a tag's place is worked out from. */
export const MOST_POINTS = 240;

/** What stands in for the pointed colour on a stock too near it: a magenta, a teal, a near-black, a near-white. */
export const POINTED_STAND_INS = ["#c2188b", "#0f8a7a", "#1c2330", "#f4f4f4"] as const;
/** What stands in for the picked colour on a stock too near it: a bright blue, a deep indigo, a near-white. */
export const PICKED_STAND_INS = ["#0a7cff", "#2a1f8f", "#f4f4f4"] as const;
/** How far a mark's colour is from the stock's at least, as ΔE in Lab, where a colour that far is to be had. */
export const MARK_APART = 45;

/**
 * The colour a mark (pointed at, picked) is drawn in over a stock: `colour` where it is far enough from the stock, else the first
 * stand-in that is, else the farthest of them. `colour` itself where either cannot be read as #rrggbb.
 */
export function markColour(colour: string, stock: string, standIns: readonly string[]): string {
  if (!isHexColour(colour) || !isHexColour(stock)) return colour;
  const candidates = [colour, ...standIns];
  const far = candidates.find((c) => deltaE(c, stock) >= MARK_APART);
  if (far !== undefined) return far;
  return candidates.reduce((best, c) => (deltaE(c, stock) > deltaE(best, stock) ? c : best));
}
export const pointedColour = (focus: string, stock: string): string => markColour(focus, stock, POINTED_STAND_INS);
export const pickedColour = (select: string, stock: string): string => markColour(select, stock, PICKED_STAND_INS);

/** A ring with no more than `MOST_POINTS` of its points, evenly spread. */
export function thinned(ring: Ring): Ring {
  if (ring.length <= MOST_POINTS) return ring;
  const step = ring.length / MOST_POINTS;
  return Array.from({ length: MOST_POINTS }, (_, i) => ring[Math.floor(i * step)]);
}

/**
 * The point within a shape (its outer ring less its holes) that lies farthest from every edge, and how far that is: where a
 * number tag fits best. Found on a grid, then on a finer one round the best of it.
 */
export function insidePoint(whole: { outer: Ring; holes?: Ring[] }): { x: number; y: number; room: number } {
  // A ring of thousands of points is thinned for this: a tag needs its place to a fraction of a tag's size, not to the edge's last bump.
  const shape = { outer: thinned(whole.outer), holes: (whole.holes ?? []).map(thinned) };
  const rings = [shape.outer, ...shape.holes];
  let [x0, x1, y0, y1] = [Infinity, -Infinity, Infinity, -Infinity];
  for (const [x, y] of shape.outer) [x0, x1, y0, y1] = [Math.min(x0, x), Math.max(x1, x), Math.min(y0, y), Math.max(y1, y)];
  let best = { x: (x0 + x1) / 2, y: (y0 + y1) / 2, room: -Infinity };
  const room = (x: number, y: number) => {
    if (!within(shape.outer, x, y) || shape.holes.some((h) => within(h, x, y))) return -Infinity;
    let least = Infinity;
    for (const r of rings) least = Math.min(least, fromEdge(r, x, y));
    return least;
  };
  for (let pass = 0; pass < 3; pass++) {
    const n = 24;
    for (let i = 0; i <= n; i++) {
      for (let j = 0; j <= n; j++) {
        const [x, y] = [x0 + ((x1 - x0) * i) / n, y0 + ((y1 - y0) * j) / n];
        const r = room(x, y);
        if (r > best.room) best = { x, y, room: r };
      }
    }
    const [wx, wy] = [(x1 - x0) / 8, (y1 - y0) / 8];
    [x0, x1, y0, y1] = [best.x - wx, best.x + wx, best.y - wy, best.y + wy];
  }
  return { x: best.x, y: best.y, room: Math.max(best.room, 0) };
}

/**
 * Where a number tag goes: on the shape where there is room for it (its `room`, the distance to the nearest edge, is over
 * `fits` of the tag's radius), else beside it, `side` (1 to the right, -1 to the left) of the shape's own box, clear of it. All in
 * the one unit, the tag's radius `tag` too.
 */
export function tagSpot(shape: { x: number; y: number; room: number }, tag: number, side: 1 | -1, fits = 1.2): { x: number; y: number; beside: boolean } {
  if (shape.room >= tag * fits) return { x: shape.x, y: shape.y, beside: false };
  return { x: shape.x + side * (shape.room + tag * 1.3), y: shape.y, beside: true };
}

/** A tag of the open step: the shape's number, where it lies in the stock (mm, Y up), at what height, and how roomy it is there. */
export interface ShapeTag {
  id: number;
  label: string;
  x: number;
  y: number;
  z: number;
  room: number;
}

/** The height of a shape's top face, mm above the stock's bottom: where its tag and its cap are. */
export function shapeTop(feature: Feature, thickness: number): number {
  if (feature.kind === "outline") return Math.max(...(feature.areas ?? []).map((a) => a.floor), feature.floor);
  return feature.top ?? Math.max(thickness, feature.floor);
}

/** The place of a tag, kept for each shape as the drawing has it: worked out again only for a shape that is another object. */
const spots = new WeakMap<object, { x: number; y: number; room: number }>();

/**
 * Where an edge's tag goes: on its line, at the middle of the side of its ring that lies highest in Y (the longer of two as high), with
 * no room, so that the tag sits beside that point on the line. An edge's shape is where the sharp corner was, filled: the whole part
 * for the bevel round its top, whose middle says nothing of the edge.
 */
export function edgeSpot(ring: Ring): { x: number; y: number; room: number } {
  let best = { x: ring[0]?.[0] ?? 0, y: ring[0]?.[1] ?? 0, room: 0 };
  let [high, long] = [-Infinity, -Infinity];
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [[ax, ay], [bx, by]] = [ring[j], ring[i]];
    const [y, length] = [(ay + by) / 2, Math.hypot(bx - ax, by - ay)];
    if (y > high + 1e-9 || (Math.abs(y - high) <= 1e-9 && length > long)) [best, high, long] = [{ x: (ax + bx) / 2, y, room: 0 }, y, length];
  }
  return best;
}

/**
 * Where an edge shape's tag goes: for a bevel along part of its rim, by the middle of its stretch, with no room; else `edgeSpot`.
 */
export function edgeSpotOf(region: Pick<DesignRegion, "outer" | "feature">): { x: number; y: number; room: number } {
  const along = alongOf(region.feature);
  if (!along) return edgeSpot(thinned(region.outer));
  const [x, y] = lineMiddle(stretchPoints(region.outer, along));
  return { x, y, room: 0 };
}

/**
 * The tags of a step's shapes, in its order: only the shapes of a part, found in the drawing, not lost and not hidden with the step
 * `open` (`shapeHidden`).
 */
export function tagsOf(regionIds: readonly number[], design: Design | null, thickness: number, open?: { type: string }, face: ShownFace = "top"): ShapeTag[] {
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  const out: ShapeTag[] = [];
  for (const id of regionIds) {
    const region = regions.get(id);
    if (!region?.feature || region.feature.lost || region.open || shapeHidden(region.feature, open, false, face)) continue;
    // The ring that is most of the shape: an outline's is its outer ring, less the holes. An edge's tag is on its line.
    let spot = spots.get(region);
    if (!spot) spots.set(region, (spot = region.feature.kind === "edge" ? edgeSpotOf(region) : insidePoint(region)));
    out.push({ id, label: String(id), x: spot.x, y: spot.y, z: shapeTop(region.feature, thickness), room: spot.room });
  }
  return out;
}

/**
 * Whether a shape shows only thin walls from above, so that a flat cap at its top is drawn for it when picked or pointed at: a
 * round hole or any shape that goes right through the part, down to its bottom. `bottom`: the part's lowest height.
 */
export function needsCap(region: Pick<DesignRegion, "feature">, bottom: number): boolean {
  const f = region.feature;
  if (!f || f.lost || (f.kind !== "area" && f.kind !== "hole")) return false;
  return f.hole?.end === "through" || f.floor <= bottom + 0.02;
}

/**
 * How a part's edge of a tied step is drawn in the drawing, over the class its look gives it: by its line, unfilled, for its shape is
 * where the sharp corner was, filled (the whole part for the bevel round its top), and a fill would say all that is cut. A thick line
 * where it is cut or pointed at, the dashes of one with nothing to cut as the class has them. Nothing for any other shape.
 */
export function edgeLineStyle(feature: Pick<Feature, "kind"> | undefined, look: Look): { fillOpacity: number; strokeWidth?: number } | undefined {
  if (feature?.kind !== "edge" || look === "plain") return undefined;
  if (look === "nothing") return { fillOpacity: 0 };
  return { fillOpacity: 0, strokeWidth: look === "pointed" ? 5 : 3.5 };
}

/**
 * The kinds of a part's shape each step that may take its depths from the part cuts, by step type, as the core has them
 * (`Tied::cuts` in heights.rs, written to core-values.json, which a test of the core holds to it): "area_with_hole" for an area
 * with a round hole, "edge_plain" for a plain edge, "edge_partial" for a bevel or rounding along part of a rim, "edge" being one bevelled or rounded all the way round.
 */
const CUT_KINDS: Readonly<Record<string, readonly string[]>> = coreValues.fromModel.cuts;

/** A shape's kind as the core's table names it: an area with a round hole apart from one without, a plain edge apart from a bevelled one, a bevel along part of a rim apart from one all the way round. */
export const kindOf = (feature: Pick<Feature, "kind" | "hole" | "edge">): string =>
  feature.kind === "area" && feature.hole !== undefined
    ? "area_with_hole"
    : isPlainEdge(feature)
      ? "edge_plain"
      : feature.kind === "edge" && feature.edge?.along !== undefined
        ? "edge_partial"
        : feature.kind;

/**
 * Whether a step can cut a shape of a part, by its kind, as the core judges it: by the core's own table (`CUT_KINDS`). Any step
 * that never takes its depths from a part: true, for it says itself what it does with a part's shape.
 */
export function stepCutsShape(type: string, feature: Pick<Feature, "kind" | "hole" | "edge">): boolean {
  const kinds = Object.hasOwn(CUT_KINDS, type) ? CUT_KINDS[type] : undefined;
  return kinds === undefined || kinds.includes(kindOf(feature));
}

/** Whether a step of this type cuts a part's plain edges, by the core's table: a chamfer alone. */
export const takesPlainEdges = (type: string): boolean => Object.hasOwn(CUT_KINDS, type) && CUT_KINDS[type].includes("edge_plain");

/** What the core calls a step tied to the model in its sentences. */
const OPERATION: Readonly<Record<string, string>> = { pocket: "pocket", contour: "contour", chamfer: "chamfer", drill: "drilling", finish: "finishing" };

/**
 * Why a step tied to the model cannot hold the plain edges it does, in the core's sentence, or null: a plain edge is a chamfer's alone
 * ("Shape 17 is a plain edge, which a pocket with depths from the part does not cut."). A lost one is said as lost, elsewhere.
 */
export function plainEdgeRefused(step: Pick<Step, "task" | "regionIds">, design: Pick<Design, "regions"> | null | undefined): string | null {
  const type = step.task.type;
  if (!Object.hasOwn(CUT_KINDS, type) || takesPlainEdges(type)) return null;
  const features = new Map((design?.regions ?? []).map((r) => [r.id, r.feature]));
  const id = step.regionIds.find((one) => isPlainEdge(features.get(one)) && !features.get(one)?.lost);
  return id === undefined ? null : `Shape ${id} is a plain edge, which a ${OPERATION[type] ?? type} with depths from the part does not cut.`;
}

/**
 * Why a step tied to the model cannot hold the bevels or roundings along part of a rim it does, in the core's sentence, or null:
 * such an edge is a chamfer's alone, by the core's table. A lost one is said as lost, elsewhere.
 */
export function partialEdgeRefused(step: Pick<Step, "task" | "regionIds">, design: Pick<Design, "regions"> | null | undefined): string | null {
  const type = step.task.type;
  if (!Object.hasOwn(CUT_KINDS, type) || CUT_KINDS[type].includes("edge_partial")) return null;
  const features = new Map((design?.regions ?? []).map((r) => [r.id, r.feature]));
  const id = step.regionIds.find((one) => {
    const feature = features.get(one);
    return feature !== undefined && !feature.lost && kindOf(feature) === "edge_partial";
  });
  return id === undefined ? null : `Shape ${id} is a bevel or rounding along part of its rim, which a ${OPERATION[type] ?? type} with depths from the part does not cut.`;
}

/**
 * Whether a part's shape is hidden: one of a face other than the first up, unless `face`, the face picked for, is that one (a
 * step of a side that has it up is open, or the switch is on it) and the drawing is not edited; a plain edge, unless a step that cuts
 * plain edges (a chamfer) is open, and always while the drawing is edited. A hidden shape is not drawn or numbered, in the drawing or in 3D, takes no pointer or click, is in no selection
 * and is not counted among the part's shapes. The one rule, which each of them asks.
 */
export function shapeHidden(feature: (Pick<Feature, "kind" | "edge"> & { key?: string }) | undefined, open: { type: string } | null | undefined, arranging: boolean, face: ShownFace = "top"): boolean {
  // A shape of a part's other face, the underside's or an edge's, kept in the drawing for the side a turn brings up, is drawn and picked
  // for that side only.
  // At a slant only the shapes of that very angle are shown: none of the face first up either.
  if (feature?.key !== undefined && (shownAngle(face) !== null ? arranging || !ofShown({ key: feature.key }, face) : faceOfKey(feature.key) !== "top" && (arranging || faceOfKey(feature.key) !== face))) return true;
  if (!isPlainEdge(feature)) return false;
  return arranging || !open || !takesPlainEdges(open.type);
}

/**
 * Whether a part's shape is of a face other than `face`, the one up where shapes are picked: it may be drawn (the flat drawing shows
 * the underside's through the material) but is not picked, for a step holds shapes of one face. Never a drawn shape.
 */
export function onOtherFace(feature: Pick<Feature, "key"> | undefined, face: ShownFace = "top"): boolean {
  return feature !== undefined && !ofShown(feature, face);
}

/**
 * Whether a shape of the drawing gives way to the pointer while a step is open, so that a shape the step can cut, drawn in the same
 * place, is the one pointed at and clicked: a countersink's edge and its hole have one circle. A part's shape, not lost, that the
 * open step cannot cut and does not hold; never while the drawing is edited, and never a drawn shape. A hidden shape (`shapeHidden`)
 * always does, open step or none: it is not there to be pointed at. A slope also gives way where the open step is a pocket on its
 * flat levels that holds shapes (`onLevels`, `slopesYield`): it is cut down to the part only, and a click there does what it did
 * before slopes were found.
 */
export function givesWay(region: Pick<DesignRegion, "id" | "feature">, step: OpenStep | undefined, arranging: boolean, face: ShownFace = "top"): boolean {
  const f = region.feature;
  if (shapeHidden(f, step, arranging, face)) return true;
  // A shape of a face that is not up is not there to be pointed at, whatever the step.
  if (!arranging && onOtherFace(f, face)) return true;
  if (!step || arranging || !f || f.lost || step.regionIds.includes(region.id)) return false;
  if (step.onLevels && isSlope(f)) return true;
  return !stepCutsShape(step.type, f);
}

/** The open step as `givesWay` reads it: its type, its shapes, and whether it is a pocket on its flat levels that holds shapes. */
export interface OpenStep {
  type: string;
  regionIds: readonly number[];
  onLevels?: boolean;
}

/**
 * By shape id, whether it gives way to the pointer (`givesWay`), among `regions`, for the 3D view to pass over it as the drawing
 * does: false for a shape the drawing has not.
 */
export function givingWay(regions: readonly Pick<DesignRegion, "id" | "feature">[], step: OpenStep | undefined, arranging: boolean, face: ShownFace = "top"): (shape: number) => boolean {
  // With no step open, or the drawing edited, only a hidden shape gives way.
  if ((!step || arranging) && face === "top" && !regions.some((region) => isPlainEdge(region.feature))) return () => false;
  const byId = new Map(regions.map((region) => [region.id, region]));
  return (shape) => {
    const region = byId.get(shape);
    return region !== undefined && givesWay(region, step, arranging, face);
  };
}

/**
 * What each plain edge of a part is drawn with as a line in 3D, by id: the line's look, where it is picked and cut or pointed at. A
 * plain edge has no faces of its own to light: its ring is drawn at the height of its line. None that is hidden with the step `open`.
 */
export function rimLooks(regions: readonly DesignRegion[], open: { type: string } | null | undefined, looks: (id: number) => Look): Map<number, Look> {
  const out = new Map<number, Look>();
  for (const region of regions) {
    if (!isPlainEdge(region.feature) || region.feature!.lost || shapeHidden(region.feature, open, false)) continue;
    const look = looks(region.id);
    if (look === "cut" || look === "pointed") out.set(region.id, look);
  }
  return out;
}

/** What each shape of a part is drawn with as a cap, by id: the cap's look where it has one. */
export function capLooks(regions: readonly DesignRegion[], bottom: number, looks: (id: number) => Look): Map<number, Look> {
  const out = new Map<number, Look>();
  for (const region of regions) {
    if (!needsCap(region, bottom)) continue;
    const look = looks(region.id);
    if (look === "cut" || look === "pointed") out.set(region.id, look);
  }
  return out;
}
