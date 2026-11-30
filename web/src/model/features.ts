// A part's shapes in the drawing: what the core finds of a placed part,
// written on a locked layer of the part's own, carried with the part when it
// is moved, turned or lifted, and taken away with it. They are never changed
// by hand. Free of the window, the reader and the core, so that it can be
// tested.

import type { Design, DesignRegion, Feature, FoundShape, Layer, PlacedModel, Project, Ring, Step, Tool } from "../core/types";
import { heldByPart, modelBox } from "../state/arrange";
import { freeName, layersOf } from "../state/layers";
import { fmt } from "../state/model";

/** The least an open area runs into the waste past its part, mm: decided by the owner, 2026-11-30. */
export const LEAST_MARGIN = 6;
/** The most the core takes, mm: `MOST_MARGIN` in `model.rs`. */
export const MOST_MARGIN = 1000;

/** True for a shape of a model's part, written from the model: it is never moved, changed or deleted by hand. */
export const isModelShape = (region: Pick<DesignRegion, "feature">): boolean => region.feature !== undefined;

/**
 * How far an open area of a part runs into the waste, mm: the widest flat end mill of the user's tool list and 1 mm more, so that
 * the tool that takes its corners runs out past the part; at least 6 mm, and no more than the core takes.
 */
export function featureMargin(tools: readonly Pick<Tool, "kind" | "diameter">[]): number {
  const widest = tools.reduce((most, tool) => (tool.kind === "flat_end" && Number.isFinite(tool.diameter) && tool.diameter > most ? tool.diameter : most), 0);
  return Math.min(MOST_MARGIN, Math.max(LEAST_MARGIN, Math.round((widest + 1) * 1000) / 1000));
}

/** The layer of a part's shapes, or undefined for a part whose shapes were never written. */
export function partLayer(design: Design, modelId: number): Layer | undefined {
  return design.layers?.find((layer) => layer.model === modelId);
}

/** The shapes of a part in the drawing. */
export function shapesOf(design: Design, modelId: number): DesignRegion[] {
  return design.regions.filter((region) => region.feature?.model === modelId);
}

/** How far the part's open areas run into the waste as they were written, mm, or null for a part without one. */
export function marginOf(design: Design, modelId: number): number | null {
  return shapesOf(design, modelId).find((region) => region.feature?.open !== undefined)?.feature?.open ?? null;
}

/** True when two placings are of the same part standing the same way, so that one's shapes are the other's carried: the same file, body and side up. */
export function sameStanding(a: PlacedModel, b: PlacedModel): boolean {
  return a.fingerprint === b.fingerprint && a.body === b.body && a.up === b.up;
}

/** The middle of the box round a part as it lies: what it is turned about. */
function middle(model: PlacedModel): [number, number] {
  const [x0, y0, x1, y1] = modelBox(model);
  return [(x0 + x1) / 2, (y0 + y1) / 2];
}

/** The cosine and sine of a turn, exact for quarter turns, so that a square stays square to the last digit. */
function turning(degrees: number): [number, number] {
  if (degrees % 90 === 0) {
    const quarter = ((Math.round(degrees / 90) % 4) + 4) % 4;
    return [[1, 0, -1, 0][quarter], [0, 1, 0, -1][quarter]];
  }
  const radians = (degrees * Math.PI) / 180;
  return [Math.cos(radians), Math.sin(radians)];
}

type Shape = { outer: Ring; holes: Ring[]; feature?: Feature };

/**
 * What takes a shape of a part placed as `before` to where it lies with the part placed as `after`, the same part standing the same
 * way: turned by the change of turn about the middle of the part's box, which then goes where the middle of the other box is, and
 * raised by the change of lift. The same rigid motion the core's placing makes, so that the shapes are those it would find. Null when
 * nothing moves.
 */
export function carrying(before: PlacedModel, after: PlacedModel): (<S extends Shape>(shape: S) => S) | null {
  const [a, b] = [middle(before), middle(after)];
  const [cos, sin] = turning((after.turn ?? 0) - (before.turn ?? 0));
  const rise = (after.lift ?? 0) - (before.lift ?? 0);
  if (cos === 1 && a[0] === b[0] && a[1] === b[1] && rise === 0) return null;
  const point = ([x, y]: readonly number[]): [number, number] => {
    const [dx, dy] = [x - a[0], y - a[1]];
    return [b[0] + dx * cos - dy * sin + 0, b[1] + dx * sin + dy * cos + 0];
  };
  const ring = (points: Ring): Ring => points.map(point);
  const raised = (feature: Feature): Feature => {
    if (rise === 0) return feature;
    const out: Feature = { ...feature, floor: feature.floor + rise };
    if (feature.top !== undefined) out.top = feature.top + rise;
    if (feature.hole?.tip !== undefined) out.hole = { ...feature.hole, tip: feature.hole.tip + rise };
    return out;
  };
  return (shape) => ({ ...shape, outer: ring(shape.outer), holes: shape.holes.map(ring), ...(shape.feature ? { feature: raised(shape.feature) } : {}) });
}

/**
 * The drawing with the shapes of a part carried from where it lay, placed as `before`, to where it lies placed as `after`: moved,
 * turned and lifted with it, without the core. Only for the same part standing the same way (`sameStanding`): a part stood on
 * another side or made to be another body has other shapes, which are written anew. The same drawing when nothing moves.
 */
export function carried(design: Design, before: PlacedModel, after: PlacedModel): Design {
  if (!sameStanding(before, after)) return design;
  const carry = carrying(before, after);
  if (!carry || !design.regions.some((region) => region.feature?.model === before.id)) return design;
  return { ...design, regions: design.regions.map((region) => (region.feature?.model === before.id ? carry(region) : region)) };
}

/** Shapes found for a part placed as `from`, made to be those of the part placed as `to`: carried there, and of its id. */
export function movedFound(found: readonly FoundShape[], from: PlacedModel, to: PlacedModel): FoundShape[] {
  const carry = sameStanding(from, to) ? carrying(from, to) : null;
  return found.map((shape) => {
    const moved = carry ? carry(shape) : shape;
    return { ...moved, feature: { ...moved.feature, model: to.id } };
  });
}

/**
 * The drawing with the layer of a part's shapes, and its id: the one it has, kept locked, or a new one under the others, named after
 * the part. A drawing without layers is given its one layer by name first, so that its shapes keep a layer of their own.
 */
function withLayer(design: Design, model: PlacedModel): { design: Design; layer: number } {
  const layers = layersOf(design);
  const had = layers.find((layer) => layer.model === model.id);
  if (had) return { design: had.locked ? design : { ...design, layers: layers.map((layer) => (layer === had ? { ...layer, locked: true } : layer)) }, layer: had.id };
  const id = layers.reduce((most, layer) => Math.max(most, layer.id), -1) + 1;
  const name = freeName(model.name, layers.map((layer) => layer.name));
  return { design: { ...design, layers: [...layers, { id, name, locked: true, model: model.id }] }, layer: id };
}

/**
 * The drawing with a part's shapes written anew from what the core found of it, placed as the drawing has it, on the part's layer,
 * which is made the first time. A shape keeps its id by its key, so that the steps that use it keep it; a new one gets an id above
 * the largest in the drawing. A shape that is not found again and that a step uses stays where it was, marked lost, so that the step
 * says it lacks it; one no step uses goes. The drawing's other shapes, drawn or of other parts, are left as they are. The shapes come
 * in the order found, largest first, so that inner ones are drawn last and take the clicks. For a drawing that is not scaled or
 * mirrored, as every drawing is once opened (`normaliseDesign`): a part's shapes are in the stock's millimetres.
 */
export function withFeatures(design: Design, modelId: number, found: readonly FoundShape[], steps: readonly Pick<Step, "regionIds">[]): Design {
  const model = design.models?.find((one) => one.id === modelId);
  if (!model) return design;
  const { design: laid, layer } = withLayer(design, model);
  const mine = shapesOf(laid, modelId);
  const byKey = new Map<string, number>();
  for (const region of mine) if (!byKey.has(region.feature!.key)) byKey.set(region.feature!.key, region.id);
  let next = laid.regions.reduce((most, region) => Math.max(most, region.id), -1) + 1;
  const taken = new Set<number>();
  const written: DesignRegion[] = found.map((shape) => {
    const old = byKey.get(shape.feature.key);
    const id = old !== undefined && !taken.has(old) ? old : next++;
    taken.add(id);
    // Found now, it is in the model's file.
    const { lost: _lost, ...feature } = shape.feature;
    return { id, layer, outer: shape.outer, holes: shape.holes, feature: { ...feature, model: modelId } };
  });
  const used = new Set(steps.flatMap((step) => step.regionIds));
  const lost = mine.filter((region) => !taken.has(region.id) && used.has(region.id)).map((region): DesignRegion => ({ ...region, layer, feature: { ...region.feature!, lost: true } }));
  return { ...laid, regions: [...laid.regions.filter((region) => region.feature?.model !== modelId), ...written, ...lost] };
}

/** One layer named as a drawing without layers has it: a drawing left with only that is written without layers again. */
const ONLY = JSON.stringify({ id: 0, name: "Layer 1" });

/** The drawing without a part's shapes and without its layer. */
export function withoutFeatures(design: Design, modelId: number): Design {
  const regions = design.regions.filter((region) => region.feature?.model !== modelId);
  const layers = design.layers?.filter((layer) => layer.model !== modelId);
  if (regions.length === design.regions.length && layers?.length === design.layers?.length) return design;
  const { layers: _all, ...rest } = design;
  const plain = !layers || layers.length === 0 || (layers.length === 1 && JSON.stringify(layers[0]) === ONLY);
  return { ...rest, regions, ...(plain ? {} : { layers }) };
}

/**
 * What is added to the question asked before the drawing is replaced, which takes every step away: that those on the parts' shapes
 * go too, though the parts stay. Empty when no step is on a part's shape.
 */
export function replaceWords(project: Pick<Project, "design" | "steps">): string {
  if (!project.design) return "";
  const held = heldByPart(project.design);
  const theirs = new Set(project.design.regions.filter(held).map((region) => region.id));
  return project.steps.some((step) => step.regionIds.some((id) => theirs.has(id))) ? " Those on the parts' shapes too." : "";
}

/** What taking a part away does to the steps: each step that loses shapes of it, with those shapes, and whether it is left with none, when it goes too. */
export function shapesLost(project: Pick<Project, "design" | "steps">, modelId: number): { id: string; name: string; shapes: number[]; emptied: boolean }[] {
  const mine = new Set(project.design ? shapesOf(project.design, modelId).map((region) => region.id) : []);
  return project.steps
    .filter((step) => step.regionIds.some((id) => mine.has(id)))
    .map((step) => ({ id: step.id, name: step.name, shapes: step.regionIds.filter((id) => mine.has(id)), emptied: step.regionIds.every((id) => mine.has(id)) }));
}

const mm = (value: number) => fmt(Math.round(value * 100) / 100);

/**
 * What a shape of a part is, in a few words, for its label in the drawing: "on bracket.step, floor 4 mm deep". Depths are below the
 * surface of stock `thickness` mm thick.
 */
export function featureWords(feature: Feature, partName: string, thickness: number): string {
  const through = feature.floor <= 1e-6;
  const depth = thickness - feature.floor;
  const deep = depth >= 0 ? `${mm(depth)} mm deep` : `${mm(-depth)} mm above the stock`;
  // A hole ending in a point: its width, its point, and how deep its tip lies, where the drill goes.
  const tip = feature.hole?.end === "point" ? feature.hole.tip : undefined;
  const pointed =
    tip !== undefined
      ? `Ø ${mm(feature.hole!.diameter)}, point${feature.hole!.angle !== undefined ? ` ${mm(feature.hole!.angle)}°` : ""}, tip ${thickness - tip >= 0 ? `${mm(thickness - tip)} mm deep` : `${mm(tip - thickness)} mm above the stock`}`
      : undefined;
  const what = pointed
    ? pointed
    : feature.kind === "area"
      ? `${feature.hole ? `Ø ${mm(feature.hole.diameter)}, ` : ""}${through ? "through" : `floor ${deep}`}${feature.open !== undefined ? ", open" : ""}`
      : `${feature.kind}, ${through ? "through" : deep}`;
  return `on ${partName}, ${what}${feature.lost ? ", lost" : ""}`;
}

/**
 * What a shape of the drawing is called where it is pointed at: by its id, as the panel's rows, the files' messages and agents name
 * it. A part's shape says which part it is of and how deep it lies, in place of its layer, which is the part's.
 */
export function shapeLabel(shape: {
  id: number;
  open: boolean;
  feature?: Feature;
  /** The part's name, or undefined for a part no longer in the drawing. */
  partName?: string;
  /** The layer's name where the drawing has several layers of drawn shapes. */
  layerName?: string;
  locked: boolean;
  /** The inlay it is in. */
  inlay?: string;
  /** The operation open that uses it. */
  usedBy?: string;
  selected: boolean;
  thickness: number;
}): string {
  const where = shape.feature ? `, ${featureWords(shape.feature, shape.partName ?? "a part no longer there", shape.thickness)}` : shape.layerName ? `, on ${shape.layerName}` : "";
  return `${shape.open ? "Line" : "Shape"} ${shape.id}${where}${shape.locked ? ", locked" : ""}${shape.inlay ? `, in ${shape.inlay}` : ""}${shape.usedBy ? `, used by ${shape.usedBy}` : ""}${shape.selected ? ", selected" : ""}`;
}
