// A part's shapes in the drawing: what the core finds of a placed part,
// written on a locked layer of the part's own, carried with the part when it
// is moved, turned or lifted, and taken away with it. They are never changed
// by hand. Free of the window, the reader and the core, so that it can be
// tested.

import type { Design, DesignRegion, Face, Feature, FlatArea, FoundShape, Layer, PlacedModel, Project, Ring, Step } from "../core/types";
import coreValues from "../core/core-values.json";
import { heldByPart, modelBox } from "../state/arrange";
import { freeName, layersOf } from "../state/layers";
import { fmt } from "../state/model";
import { edgeShifted, onPage } from "./edgePage";
import { faceOfShape, isEdgeFace, isOtherFace, isUnderside } from "./shapeFaces";
import { stanceOf } from "./stance";

/** The widest margin round a part's outline the core takes, mm: `MOST_MARGIN` in `model.rs`. */
export const MOST_MARGIN: number = coreValues.fromModel.margin.max;

/** True for a shape of a model's part, written from the model: it is never moved, changed or deleted by hand. */
export const isModelShape = (region: Pick<DesignRegion, "feature">): boolean => region.feature !== undefined;

/** The layer of a part's shapes, or undefined for a part whose shapes were never written. */
export function partLayer(design: Design, modelId: number): Layer | undefined {
  return design.layers?.find((layer) => layer.model === modelId);
}

/**
 * The shapes of a part in the drawing as the screen has them: those of the face first up. The shapes of the other faces, the one
 * underneath and the edges, which the drawing keeps beside them once a turn brings that face up (`allShapesOf`, `undersideOf`,
 * `shapesOfFace`), are not among them, so that what is said and drawn of a part is what it was before them.
 */
export function shapesOf(design: Design, modelId: number): DesignRegion[] {
  return design.regions.filter((region) => region.feature?.model === modelId && !isOtherFace(region.feature));
}

/** The shapes of a part in the drawing of both faces: what writing the part's shapes anew, replacing its file and taking it away work on. */
export function allShapesOf(design: Design, modelId: number): DesignRegion[] {
  return design.regions.filter((region) => region.feature?.model === modelId);
}

/** The shapes of a part in the drawing that are of the face first underneath. */
export function undersideOf(design: Design, modelId: number): DesignRegion[] {
  return design.regions.filter((region) => region.feature?.model === modelId && isUnderside(region.feature));
}

/** The shapes of a part in the drawing that are of `face`: the face first up's are `shapesOf`, the underside's `undersideOf`, an edge's the part as that edge's page sees it. */
export function shapesOfFace(design: Design, modelId: number, face: Face): DesignRegion[] {
  return design.regions.filter((region) => region.feature?.model === modelId && faceOfShape(region.feature) === face);
}

/**
 * The shapes of a part as Layers count them: not its plain edges, which show only while a chamfer is open, so that the
 * count of a part's shapes is what it was before plain edges were found.
 */
export function countedShapes(regions: readonly DesignRegion[]): DesignRegion[] {
  return regions.filter((region) => !isPlainEdge(region.feature) && !isOtherFace(region.feature));
}

/** How many shapes a drawing has, as the page and an agent count them (`countedShapes`): not the parts' plain edges. 0 for none. */
export const shapeCountOf = (design: Pick<Design, "regions"> | null | undefined): number => (design ? countedShapes(design.regions).length : 0);

/** Of the shapes `ids`, those counted (`countedShapes`): not a part's plain edges. */
export function countedIds(design: Pick<Design, "regions">, ids: readonly number[]): number[] {
  const plain = new Set(design.regions.filter((region) => isPlainEdge(region.feature) || isOtherFace(region.feature)).map((region) => region.id));
  return ids.filter((id) => !plain.has(id));
}

/** True when two placings are of the same part standing the same way, so that one's shapes are the other's carried: the same file and size, body, side up and tilt. */
export function sameStanding(a: PlacedModel, b: PlacedModel): boolean {
  return a.fingerprint === b.fingerprint && a.body === b.body && stanceOf(a) === stanceOf(b);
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
 * raised by the change of lift. The same rigid motion the core's placing makes, so that the shapes are those it would find. A shape of
 * an edge lies on that edge's page, where a move or a lift is a move along the page's axes (`onPage`) and a turn in place is no
 * motion of the page at all: such a shape is marked lost, to be found again. Null when nothing moves.
 */
export function carrying(before: PlacedModel, after: PlacedModel): (<S extends Shape>(shape: S) => S) | null {
  const [a, b] = [middle(before), middle(after)];
  const [cos, sin] = turning((after.turn ?? 0) - (before.turn ?? 0));
  const lifted = (after.lift ?? 0) - (before.lift ?? 0);
  if (cos === 1 && a[0] === b[0] && a[1] === b[1] && lifted === 0) return null;
  const point = ([x, y]: readonly number[]): [number, number] => {
    const [dx, dy] = [x - a[0], y - a[1]];
    return [b[0] + dx * cos - dy * sin + 0, b[1] + dx * sin + dy * cos + 0];
  };
  const ring = (points: Ring): Ring => points.map(point);
  // The areas an outline keeps go with it: moved and turned, and raised.
  const area = (kept: FlatArea, rise: number): FlatArea => {
    const out: FlatArea = { ...kept, outer: ring(kept.outer), floor: kept.floor + rise };
    if (kept.holes) out.holes = kept.holes.map(ring);
    if (kept.top !== undefined) out.top = kept.top + rise;
    return out;
  };
  // A part turned in its place has other shapes seen from an edge, not these turned: they are found again, and marked lost until then.
  const same = cos === 1 && sin === 0;
  const raised = (feature: Feature): Feature => {
    // A shape of the face underneath has its heights above the bottom with that face up: lifting the part lowers them by as much.
    const rise = isUnderside(feature) ? -lifted : lifted;
    const out: Feature = { ...feature, floor: feature.floor + rise };
    if (feature.top !== undefined) out.top = feature.top + rise;
    if (feature.hole?.tip !== undefined) out.hole = { ...feature.hole, tip: feature.hole.tip + rise };
    if (feature.areas) out.areas = feature.areas.map((kept) => area(kept, rise));
    return out;
  };
  return (shape) => {
    const face = shape.feature ? faceOfShape(shape.feature) : "top";
    // A shape of a direction moves with the part along the bar only: any other move, and a turn in place, is not one the page can
    // work out on its page, and it is marked lost.
    if (face === null && !(same && a[1] === b[1] && lifted === 0)) return { ...shape, feature: { ...shape.feature!, lost: true } };
    // A shape of an edge's page moves by what the part's move is on that page: its place along the page's axes and its height.
    if (isEdgeFace(face)) return same ? edgeShifted(shape, onPage(face, [b[0] - a[0], b[1] - a[1], lifted])) : { ...shape, feature: { ...shape.feature!, lost: true } };
    return { ...shape, outer: ring(shape.outer), holes: shape.holes.map(ring), ...(shape.feature ? { feature: raised(shape.feature) } : {}) };
  };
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
export function withLayer(design: Design, model: PlacedModel): { design: Design; layer: number } {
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
  const mine = allShapesOf(laid, modelId);
  const byKey = new Map<string, number>();
  // The one in place before one marked lost, where a key has both.
  for (const region of [...mine.filter((r) => !r.feature!.lost), ...mine.filter((r) => r.feature!.lost)]) if (!byKey.has(region.feature!.key)) byKey.set(region.feature!.key, region.id);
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
  const lost = mine
    .filter((region) => !taken.has(region.id) && used.has(region.id))
    .map((region): DesignRegion => ({ ...region, layer, feature: { ...region.feature!, lost: true } }));
  return { ...laid, regions: [...laid.regions.filter((region) => region.feature?.model !== modelId), ...written, ...lost] };
}

/** What writing a part's shapes for a new version of its file changed, by the old shapes and the new. */
export interface Rematched {
  /** Old shapes found again, whose outline or heights are not as they were, by more than a thousandth of a millimetre. */
  changed: number[];
  /** Of those changed, the ones a step holds whose cut is not as it was: their heights, through or not, a hole's or an edge's numbers. */
  inSteps: number[];
  /** Old shapes found again as they were. */
  same: number[];
  /** New shapes the old part had none of: their new ids. */
  added: number[];
  /** Old shapes not found again that a step uses: kept where they were, marked lost. */
  lost: number[];
  /** Old shapes not found again that no step uses: taken away. */
  gone: number[];
}

/** How near two numbers of a shape are to be the same, mm: the last digits of a float after a move or a turn are not a change. */
export const NEAR = 0.001;

/** Whether two shapes, or any of their parts, are the same: numbers within `within`, everything else alike. A field missing is as one undefined. */
export function near(a: unknown, b: unknown, within = NEAR): boolean {
  if (typeof a === "number" && typeof b === "number") return Math.abs(a - b) <= within;
  if (Array.isArray(a) || Array.isArray(b)) return Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((one, i) => near(one, b[i], within));
  if (a !== null && b !== null && typeof a === "object" && typeof b === "object") {
    const [x, y] = [a as Record<string, unknown>, b as Record<string, unknown>];
    return [...new Set([...Object.keys(x), ...Object.keys(y)])].every((key) => near(x[key], y[key], within));
  }
  return a === b;
}

/** What of a shape tells what a step cuts of it, beside its outline: its kind, its heights, a hole's and an edge's numbers. */
// The heights of the areas an outline keeps are a pocket's cut on it.
const cutOf = (feature: Feature) => ({ kind: feature.kind, top: feature.top, floor: feature.floor, hole: feature.hole, edge: feature.edge, areas: feature.areas?.map((a) => [a.top, a.floor, a.open ?? false]) });

/**
 * Whether `matches` is an answer of the core's matching for so many old shapes and so many new: one entry to each old shape, null
 * or the place of a new one. Two old shapes that name one new one are let through: the first keeps it (`withMatched`).
 */
export function isMatching(matches: unknown, old: number, found: number): matches is (number | null)[] {
  return Array.isArray(matches) && matches.length === old && matches.every((m) => m === null || (Number.isInteger(m) && m >= 0 && m < found));
}

/**
 * The drawing with a part's shapes written for a new version of its file, from what the core found of it, `found`, and which of
 * them each of the part's present shapes is, `matches`, the old in the drawing's order. A shape found again keeps its id, and takes
 * the new shape's outline and heights, so that a step keeps it, cut as the new file has it. An old shape not found again that a
 * step uses stays where it was, marked lost, and is cut by nothing; one no step uses goes. A new shape that is none of the old gets
 * an id above the largest. Two old shapes that name one new one: the first in the drawing's order is it, the other is not found
 * again. For a drawing that is not scaled or mirrored, as `withFeatures`.
 */
export function withMatched(design: Design, modelId: number, matches: readonly (number | null)[], found: readonly FoundShape[], steps: readonly Pick<Step, "regionIds">[]): { design: Design; what: Rematched } {
  const model = design.models?.find((one) => one.id === modelId);
  const what: Rematched = { changed: [], inSteps: [], same: [], added: [], lost: [], gone: [] };
  if (!model) return { design, what };
  const { design: laid, layer } = withLayer(design, model);
  const old = allShapesOf(laid, modelId);
  const used = new Set(steps.flatMap((step) => step.regionIds));
  const idOf = new Map<number, number>();
  old.forEach((region, i) => {
    const j = matches[i];
    if (j !== null && j !== undefined && !idOf.has(j)) idOf.set(j, region.id);
  });
  let next = laid.regions.reduce((most, region) => Math.max(most, region.id), -1) + 1;
  const written: DesignRegion[] = found.map((shape, j) => {
    const { lost: _lost, ...feature } = shape.feature;
    const id = idOf.get(j) ?? next++;
    const region: DesignRegion = { id, layer, outer: shape.outer, holes: shape.holes, feature: { ...feature, model: modelId } };
    const was = old.find((one) => one.id === id);
    if (!was) what.added.push(id);
    else if (near([was.outer, was.holes, { ...was.feature, lost: undefined }], [region.outer, region.holes, region.feature])) what.same.push(id);
    else {
      what.changed.push(id);
      if (used.has(id) && !near(cutOf(was.feature!), cutOf(region.feature!))) what.inSteps.push(id);
    }
    return region;
  });
  const kept = new Set(idOf.values());
  const lost: DesignRegion[] = [];
  for (const region of old) {
    if (kept.has(region.id)) continue;
    if (used.has(region.id)) {
      lost.push({ ...region, layer, feature: { ...region.feature!, lost: true } });
      what.lost.push(region.id);
    } else what.gone.push(region.id);
  }
  return { design: { ...laid, regions: [...laid.regions.filter((region) => region.feature?.model !== modelId), ...written, ...lost] }, what };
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
 * go too, though the parts stay, and so do those that turn a part. Empty when no step is on a part or its shapes.
 */
export function replaceWords(project: Pick<Project, "design" | "steps">): string {
  if (!project.design) return "";
  const held = heldByPart(project.design);
  const theirs = new Set(project.design.regions.filter(held).map((region) => region.id));
  if (project.steps.some((step) => turnedPart(step) !== null)) return " Those on the parts too.";
  return project.steps.some((step) => step.regionIds.some((id) => theirs.has(id))) ? " Those on the parts' shapes too." : "";
}

/** The part a step turns as it cuts (a lathe profile, grooves, a parting off), or null. Such a step names the part and holds no shapes of it. */
export function turnedPart(step: Pick<Project["steps"][number], "task">): number | null {
  const task = step.task;
  return task?.type === "lathe" || task?.type === "part_off" || task?.type === "grooves" || task?.type === "bar_thread" ? task.model : null;
}

/** The steps that turn a part, which go when it does: its id would be given to the next part placed. */
export function turningSteps(steps: Project["steps"], modelId: number): Project["steps"] {
  return steps.filter((step) => turnedPart(step) === modelId);
}

/** What taking a part away does to the steps: each step that loses shapes of it, with those shapes, and whether it is left with none, when it goes too. */
export function shapesLost(project: Pick<Project, "design" | "steps">, modelId: number): { id: string; name: string; shapes: number[]; emptied: boolean }[] {
  const mine = new Set(project.design ? allShapesOf(project.design, modelId).map((region) => region.id) : []);
  return project.steps
    .filter((step) => step.regionIds.some((id) => mine.has(id)))
    .map((step) => ({ id: step.id, name: step.name, shapes: step.regionIds.filter((id) => mine.has(id)), emptied: step.regionIds.every((id) => mine.has(id)) }));
}

const mm = (value: number) => fmt(Math.round(value * 100) / 100);

/**
 * The included angle of the V-bit that cuts a bevel, degrees: twice its angle off upright, which the file keeps. Undefined for a
 * rounding. What someone at the machine reads an angle as.
 */
export const bitAngle = (edge: { angle?: number }): number | undefined => (edge.angle !== undefined ? 2 * edge.angle : undefined);

/**
 * True for a part's plain edge: a sharp level edge all round a ring at one height, which the model neither bevels nor rounds, an edge
 * of no width with neither an angle nor a radius (`is_plain_edge` in the core's heights.rs). Only a chamfer cuts one, to a width typed.
 */
export function isPlainEdge(feature: Pick<Feature, "kind" | "edge"> | undefined | null): boolean {
  const edge = feature?.edge;
  return feature?.kind === "edge" && edge !== undefined && edge.width === 0 && edge.angle === undefined && edge.radius === undefined;
}

/**
 * True for a part's slope: sloped or curved faces that hang together, seen from above, a shape of kind `surface`, its top their
 * highest point and its floor their lowest. Only a pocket down to the part cuts one.
 */
export const isSlope = (feature: Pick<Feature, "kind"> | undefined | null): boolean => feature?.kind === "surface";

/** What the page calls a kind of a part's shape: a surface is a "slope"; any other kind by its own name. */
export const kindWord = (kind: string): string => (kind === "surface" ? "slope" : kind);

/** How deep a line lies below the surface of stock `thickness` mm thick, `at` mm above its bottom: "3 mm down", or "at the top". */
const downWords = (at: number, thickness: number): string => {
  const down = thickness - at;
  return Math.abs(down) < 0.005 ? "at the top" : down > 0 ? `${mm(down)} mm down` : `${mm(-down)} mm above the stock`;
};

/**
 * What a shape of a part is, in a few words, for its label in the drawing: "on bracket.step, floor 4 mm deep". Depths are below the
 * surface of stock `thickness` mm thick.
 */
export function featureWords(feature: Feature, partName: string, thickness: number, alongLength?: number): string {
  const through = feature.floor <= 1e-6;
  const depth = thickness - feature.floor;
  const deep = depth >= 0 ? `${mm(depth)} mm deep` : `${mm(-depth)} mm above the stock`;
  // A hole ending in a point: its width, its point, and how deep its tip lies, where the drill goes.
  const tip = feature.hole?.end === "point" ? feature.hole.tip : undefined;
  const pointed =
    tip !== undefined
      ? `Ø ${mm(feature.hole!.diameter)}, point${feature.hole!.angle !== undefined ? ` ${mm(feature.hole!.angle)}°` : ""}, tip ${thickness - tip >= 0 ? `${mm(thickness - tip)} mm deep` : `${mm(tip - thickness)} mm above the stock`}`
      : undefined;
  // An edge: a bevel's width and the V-bit that cuts it, or a rounding's radius, the side the material is cut away on, and its foot.
  const edge = feature.edge;
  const bit = edge ? bitAngle(edge) : undefined;
  // A plain edge has no bevel, width or foot of its own: only its side and how deep its line lies.
  const edged = edge && isPlainEdge(feature)
    ? `plain edge, ${edge.side}, ${downWords(feature.floor, thickness)}`
    : edge
    ? `${bit !== undefined ? `bevel ${mm(edge.width)} mm, V-bit ${mm(bit)}°` : edge.radius !== undefined ? `rounded r ${mm(edge.radius)}` : `edge ${mm(edge.width)} wide`}${alongLength !== undefined ? `, along ${mm(alongLength)} mm` : ""}, ${edge.side}, foot ${through ? "at the bottom" : deep}`
    : undefined;
  // A slope: from its highest point down to its lowest.
  const below = (at: number) => (thickness - at >= 0 ? mm(thickness - at) : `${mm(at - thickness)} above`);
  const sloped = isSlope(feature) ? `slope, ${below(feature.top ?? thickness)} to ${below(feature.floor)} mm deep` : undefined;
  const what = pointed
    ? pointed
    : edged
      ? edged
    : sloped
      ? sloped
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
  /** Of a bevel along part of its rim: the length of the stretch, mm. */
  alongLength?: number;
}): string {
  const where = shape.feature ? `, ${featureWords(shape.feature, shape.partName ?? "a part no longer there", shape.thickness, shape.alongLength)}` : shape.layerName ? `, on ${shape.layerName}` : "";
  return `${shape.open ? "Line" : "Shape"} ${shape.id}${where}${shape.locked ? ", locked" : ""}${shape.inlay ? `, in ${shape.inlay}` : ""}${shape.usedBy ? `, used by ${shape.usedBy}` : ""}${shape.selected ? ", selected" : ""}`;
}
