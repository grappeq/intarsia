// A selection in Edit that holds parts beside drawn shapes: its box, moving
// it, the height of its parts in the stock, centring and aligning it, and
// what of the toolbar is not for a part. Pure functions over the design,
// free of the window, so that they can be tested.
//
// A part is selected as a whole, by its model's id: its shapes are its own,
// written from the model, and go where it goes. Drawn shapes are selected by
// their ids, as ever. A selection of drawn shapes alone is moved and centred
// by the same functions as before, so that a drawing without a part works
// exactly as it did.
//
// Places here are in the stock's millimetres, as a part's are: a drawn
// shape's box is had through `placedBox`, which minds a drawing that is
// scaled or mirrored, and it is moved through `moveOnBoard`, which minds the
// same.

import type { Design, FoundShape, PlacedModel, Project } from "../core/types";
import { allShapesOf, carrying, partLayer, shapesLost, turningSteps, withFeatures } from "../model/features";
import { liftedTo, MOST_AWAY, movedBy, movedTo, removeModel, tidyTurn, withModel } from "../model/place";
import { centreOnBoard, duplicateShapes, emptiedSteps, heldByPart, modelBox, moveOnBoard, placedBox, removeShapes, rotateOnBoard, type Box, type Placed } from "./arrange";

/** Which point of the parts' height Z is of: their top, their middle or their bottom. */
export type ZRef = "top" | "middle" | "bottom";

/** True for a part of the drawing that can be selected: one whose layer is not hidden. */
export function partPickable(design: Pick<Design, "models" | "layers">, id: number): boolean {
  if (!(design.models ?? []).some((model) => model.id === id)) return false;
  return !partLayer(design as Design, id)?.hidden;
}

/** The parts of a selection that can still be selected in the drawing, each once, in the order given. */
export function partsKept(design: Pick<Design, "models" | "layers"> | null, parts: readonly number[]): number[] {
  if (!design) return [];
  return [...new Set(parts)].filter((id) => partPickable(design, id));
}

/** The placed parts a selection names, in the drawing's order. */
export function partsIn(design: Pick<Design, "models">, parts: readonly number[]): PlacedModel[] {
  const chosen = new Set(parts);
  return (design.models ?? []).filter((model) => chosen.has(model.id));
}

/**
 * Shapes named for a selection made in Edit, told apart: the drawn ones stay shapes, and one of a part's shapes stands for its part,
 * which is selected as a whole.
 */
export function splitShapes(design: Design, ids: readonly number[]): { shapes: number[]; parts: number[] } {
  const held = heldByPart(design);
  const byId = new Map(design.regions.map((region) => [region.id, region]));
  const shapes: number[] = [];
  const parts: number[] = [];
  for (const id of ids) {
    const region = byId.get(id);
    if (region && held(region)) {
      if (!parts.includes(region.feature!.model)) parts.push(region.feature!.model);
    } else shapes.push(id);
  }
  return { shapes, parts };
}

/** The part a shape is of, when it is one of a part's shapes in the drawing; null for a drawn shape or none. */
export function partOfShape(design: Design, id: number): number | null {
  const region = design.regions.find((one) => one.id === id);
  return region && heldByPart(design)(region) ? region.feature!.model : null;
}

const tidy = (mm: number) => Math.round(mm * 1e6) / 1e6 + 0;

/** The box round a part as it lies, as the core has it, with the last digits of a quarter turn's sine and cosine left off. */
export function partBox(model: PlacedModel): Box {
  return modelBox(model).map(tidy) as Box;
}

/** The box round a selection of drawn shapes and parts: left, bottom, width and height in the stock's millimetres. */
export function selectionBox(design: Design, shapes: readonly number[], parts: readonly number[]): Placed | null {
  const drawn = placedBox(design, [...shapes]);
  let box: Box | null = drawn ? [drawn.x, drawn.y, drawn.x + drawn.width, drawn.y + drawn.height] : null;
  for (const model of partsIn(design, parts)) {
    const b = partBox(model);
    box = box ? [Math.min(box[0], b[0]), Math.min(box[1], b[1]), Math.max(box[2], b[2]), Math.max(box[3], b[3])] : b;
  }
  return box && { x: box[0], y: box[1], width: box[2] - box[0], height: box[3] - box[1] };
}

/** A move of the parts held so that none goes further from the stock's corner than the core takes: one move that all of them make. */
export function heldMove(models: readonly PlacedModel[], dx: number, dy: number): [number, number] {
  for (const model of models) {
    dx = Math.min(MOST_AWAY - model.at[0], Math.max(-MOST_AWAY - model.at[0], dx));
    dy = Math.min(MOST_AWAY - model.at[1], Math.max(-MOST_AWAY - model.at[1], dy));
  }
  return [dx + 0, dy + 0];
}

/**
 * Moves the drawn shapes and the parts of a selection by so much, in the stock's millimetres, together: one change. A part carries
 * its shapes. At the furthest a part may lie, the whole selection stops with it, so that what is drawn over a part stays on it.
 */
export function moveSelection(design: Design, shapes: readonly number[], parts: readonly number[], dx: number, dy: number): Design {
  const models = partsIn(design, parts);
  if (!Number.isFinite(dx) || !Number.isFinite(dy)) return design;
  [dx, dy] = heldMove(models, dx, dy);
  let out = shapes.length > 0 ? moveOnBoard(design, [...shapes], dx, dy) : design;
  if (dx === 0 && dy === 0) return out;
  for (const model of models) out = withModel(out, model.id, (m) => movedBy(m, dx, dy));
  return out;
}

/** Puts the middle of the selection on the middle of the stock, across ("x") or up ("y"). Drawn shapes alone are centred as ever. */
export function centreSelection(design: Design, shapes: readonly number[], parts: readonly number[], axis: "x" | "y"): Design {
  if (partsIn(design, parts).length === 0) return centreOnBoard(design, [...shapes], axis);
  const box = selectionBox(design, shapes, parts);
  if (!box) return design;
  const dx = axis === "x" ? (design.width * design.scale) / 2 - (box.x + box.width / 2) : 0;
  const dy = axis === "y" ? (design.height * design.scale) / 2 - (box.y + box.height / 2) : 0;
  return moveSelection(design, shapes, parts, dx, dy);
}

/** A point of a box, `at` counted from its left and bottom as fractions of it. */
const pointOf = (box: Placed, at: readonly [number, number]): [number, number] => [box.x + at[0] * box.width, box.y + at[1] * box.height];

/**
 * Turns a selection counter-clockwise by `degrees` about Z, as the stock shows it. Drawn shapes alone turn about the middle of their
 * box, as ever. A selection that holds a part turns as one about the middle of its box, the parts with their shapes and the drawn
 * shapes with them, so that what is drawn over a part stays on it; and is then moved so that the point `anchor` of its box, counted
 * from the box's left and bottom, is where it was.
 */
export function turnSelection(design: Design, shapes: readonly number[], parts: readonly number[], degrees: number, anchor: readonly [number, number]): Design {
  const models = partsIn(design, parts);
  if (models.length === 0) return rotateOnBoard(design, [...shapes], degrees);
  const before = selectionBox(design, shapes, parts);
  if (!before || !Number.isFinite(degrees) || degrees % 360 === 0) return design;
  const [cx, cy] = pointOf(before, [0.5, 0.5]);
  const quarter = ((Math.round(degrees / 90) % 4) + 4) % 4;
  const exact = degrees % 90 === 0;
  const cos = exact ? [1, 0, -1, 0][quarter] : Math.cos((degrees * Math.PI) / 180);
  const sin = exact ? [0, 1, 0, -1][quarter] : Math.sin((degrees * Math.PI) / 180);
  // How far a middle goes when it is turned about the selection's middle: each piece turns about its own middle, and then goes there.
  const carried = ([x, y]: [number, number]): [number, number] => [cx + (x - cx) * cos - (y - cy) * sin - x, cy + (x - cx) * sin + (y - cy) * cos - y];
  const middle = (b: Box): [number, number] => [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2];
  // Worked out first, and made once: the drawn shapes turned, and each part turned where the turn takes it, none of it held yet.
  const drawn = placedBox(design, [...shapes]);
  const turnedShapes = drawn ? rotateOnBoard(design, [...shapes], degrees) : design;
  const shapesBy = drawn ? carried(pointOf(drawn, [0.5, 0.5])) : ([0, 0] as [number, number]);
  const placed = models.map((model) => {
    const turn = tidyTurn((model.turn ?? 0) + degrees);
    const { turn: _was, ...rest } = model;
    const turned: PlacedModel = turn === 0 ? rest : { ...rest, turn };
    const [wanted, now] = [middle(partBox(model)), middle(partBox(turned))];
    const by = carried(wanted);
    return { id: model.id, turned, at: [model.at[0] + wanted[0] + by[0] - now[0], model.at[1] + wanted[1] + by[1] - now[1]] as [number, number] };
  });
  // The box of all of it as it then lies, and the move that puts its reference point back.
  let box: Box | null = null;
  const take = (b: Box) => (box = box ? [Math.min(box[0], b[0]), Math.min(box[1], b[1]), Math.max(box[2], b[2]), Math.max(box[3], b[3])] : b);
  const shapesBox = drawn && placedBox(turnedShapes, [...shapes]);
  if (shapesBox) take([shapesBox.x + shapesBy[0], shapesBox.y + shapesBy[1], shapesBox.x + shapesBox.width + shapesBy[0], shapesBox.y + shapesBox.height + shapesBy[1]]);
  for (const one of placed) take(partBox({ ...one.turned, at: one.at }));
  const after: Box = box!;
  const [x0, y0] = pointOf(before, anchor);
  const [x1, y1] = pointOf({ x: after[0], y: after[1], width: after[2] - after[0], height: after[3] - after[1] }, anchor);
  // Held as one where a part would go further than the core takes, so that what is drawn over it stays on it.
  let [dx, dy] = [x0 - x1, y0 - y1];
  for (const one of placed) {
    dx = Math.min(MOST_AWAY - one.at[0], Math.max(-MOST_AWAY - one.at[0], dx));
    dy = Math.min(MOST_AWAY - one.at[1], Math.max(-MOST_AWAY - one.at[1], dy));
  }
  let out = drawn ? moveOnBoard(turnedShapes, [...shapes], shapesBy[0] + dx, shapesBy[1] + dy) : design;
  for (const one of placed) out = withModel(out, one.id, () => movedTo(one.turned, [one.at[0] + dx, one.at[1] + dy]));
  return out;
}

/** How far the bottom and the top of the selected parts are above the stock's bottom, all of them together, mm; null without a part. */
function heights(design: Design, parts: readonly number[]): [number, number] | null {
  const models = partsIn(design, parts);
  if (models.length === 0) return null;
  const bottom = Math.min(...models.map((model) => model.lift ?? 0));
  const top = Math.max(...models.map((model) => (model.lift ?? 0) + model.size[2]));
  return [bottom, top];
}

/** Which way up of the parts' height a Z reference point is, as a fraction of it from the bottom. */
const zFraction = (ref: ZRef): number => (ref === "bottom" ? 0 : ref === "top" ? 1 : 0.5);

/**
 * Z of the selected parts: 0 at the stock's top and less below it, of their top, middle or bottom, all of them together. With the
 * bottom, a part that stands on the stock's bottom in stock `thickness` mm thick is at −`thickness`. Null without a part.
 */
export function selectionZ(design: Design, parts: readonly number[], thickness: number, ref: ZRef): number | null {
  const span = heights(design, parts);
  if (!span) return null;
  return tidy(span[0] + zFraction(ref) * (span[1] - span[0]) - thickness);
}

/** How tall the selected parts are together, from the lowest bottom to the highest top, mm; null without a part. */
export function selectionTall(design: Design, parts: readonly number[]): number | null {
  const span = heights(design, parts);
  return span && tidy(span[1] - span[0]);
}

/** A rise or fall of the parts held at the material's bottom and at the most the core takes: one that all of them make. */
export function heldLift(models: readonly PlacedModel[], by: number): number {
  const lifts = models.map((model) => model.lift ?? 0);
  return Math.min(MOST_AWAY - Math.max(...lifts), Math.max(by, -Math.min(...lifts))) + 0;
}

/**
 * The selected parts raised or lowered so that their Z, of the point `ref`, is `z`: all by the same amount. They go no lower than
 * the stock's bottom, and no higher than the core takes: the lowest of them then sits on the bottom, or the highest at that height,
 * and the others keep their heights from it.
 */
export function withSelectionZ(design: Design, parts: readonly number[], thickness: number, ref: ZRef, z: number): Design {
  const now = selectionZ(design, parts, thickness, ref);
  const models = partsIn(design, parts);
  if (now === null || !Number.isFinite(z)) return design;
  const by = heldLift(models, z - now);
  if (by === 0) return design;
  let out = design;
  for (const model of models) out = withModel(out, model.id, (m) => liftedTo(m, (m.lift ?? 0) + by));
  return out;
}

/** The lift that puts a part's top at the stock's top, Z 0: none for one as tall as the stock or taller, which sits on its bottom. */
const flushLift = (model: PlacedModel, thickness: number) => tidy(Math.min(MOST_AWAY, Math.max(0, thickness - model.size[2])));

/**
 * Each selected part with its top at the stock's top, Z 0: one taller than the stock sits on its bottom. Each part by itself, not
 * all by one amount: each is to be flush, whatever height it had.
 */
export function flushWithTop(design: Design, parts: readonly number[], thickness: number): Design {
  let out = design;
  for (const model of partsIn(design, parts)) out = withModel(out, model.id, (m) => liftedTo(m, flushLift(m, thickness)));
  return out;
}

/** Each selected part sitting on the stock's bottom, each by itself. */
export function sitOnBottom(design: Design, parts: readonly number[]): Design {
  let out = design;
  for (const model of partsIn(design, parts)) out = withModel(out, model.id, (m) => liftedTo(m, 0));
  return out;
}

/** The lift that puts a part's middle at half the material's thickness. */
export const centreLift = (model: PlacedModel, thickness: number) => tidy(Math.min(MOST_AWAY, Math.max(0, (thickness - model.size[2]) / 2)));

/** Each selected part with its middle at half the material's thickness, each by itself. */
export function centreInHeight(design: Design, parts: readonly number[], thickness: number): Design {
  let out = design;
  for (const model of partsIn(design, parts)) out = withModel(out, model.id, (m) => liftedTo(m, centreLift(m, thickness)));
  return out;
}

/** Why a selection cannot be centred up and down: a part of it is taller than the material. Null where none is. */
export const tallerThanMaterial = (design: Design, parts: readonly number[], thickness: number): string | null => (partsIn(design, parts).some((model) => model.size[2] > thickness) ? TALLER : null);

/** Whether every selected part is flush with the material's top already, whether every one sits on its bottom (both, for a part as
 * tall as the material), and whether every one is centred in its height. */
export function alignHolds(design: Design, parts: readonly number[], thickness: number): { flush: boolean; sit: boolean; centre: boolean } {
  const models = partsIn(design, parts);
  if (models.length === 0) return { flush: false, sit: false, centre: false };
  return {
    flush: models.every((model) => (model.lift ?? 0) === flushLift(model, thickness)),
    sit: models.every((model) => (model.lift ?? 0) === 0),
    centre: models.every((model) => (model.lift ?? 0) === centreLift(model, thickness)),
  };
}

/** The parts that can be selected whose boxes lie wholly inside a box in the stock's millimetres: left, bottom, right, top. */
export function partsInBox(design: Design, box: Box): number[] {
  return (design.models ?? [])
    .filter((model) => {
      const b = partBox(model);
      return b[0] >= box[0] && b[1] >= box[1] && b[2] <= box[2] && b[3] <= box[3] && partPickable(design, model.id);
    })
    .map((model) => model.id);
}

/** How far a copy lies beside what it is copied from, past its box, in the stock's millimetres. */
export const COPY_GAP = 5;

/**
 * Copies a selection and puts the copy beside it, to the right by the width of the selection's box and `gap`. Drawn shapes alone are
 * copied as ever. A part's copy is a second placing of the same STEP file, with its own shapes on a layer of its own, copied from
 * those of the part, carried with it: no shape is worked out anew. A shape of the part that is lost is not copied. Gives the drawing
 * with the copies, and the ids of the copied shapes and parts, to be selected.
 */
export function copySelection(design: Design, shapes: readonly number[], parts: readonly number[], gap = COPY_GAP): { design: Design; shapes: number[]; parts: number[] } {
  const models = partsIn(design, parts);
  if (models.length === 0) {
    const copy = duplicateShapes(design, [...shapes], gap / design.scale);
    return { design: copy.design, shapes: copy.ids, parts: [] };
  }
  const box = selectionBox(design, shapes, parts)!;
  const [by] = heldMove(models, box.width + gap, 0);
  let out = design;
  let copied: number[] = [];
  const drawn = placedBox(design, [...shapes]);
  if (drawn) {
    const copy = duplicateShapes(design, [...shapes], gap / design.scale);
    // A copy of drawn shapes lies past their own box; it is put past that of the whole selection.
    const went = placedBox(copy.design, copy.ids)!;
    out = moveOnBoard(copy.design, copy.ids, drawn.x + by - went.x, 0);
    copied = copy.ids;
  }
  const made: number[] = [];
  for (const model of models) {
    const id = (out.models ?? []).reduce((most, other) => Math.max(most, other.id), 0) + 1;
    const copy = movedTo({ ...model, id }, [model.at[0] + by, model.at[1]]);
    out = { ...out, models: [...(out.models ?? []), copy] };
    // A part whose shapes were never written has none to copy, and no layer: its copy is the same.
    if (partLayer(design, model.id)) {
      const carry = carrying(model, copy);
      const found: FoundShape[] = allShapesOf(design, model.id)
        .filter((region) => !region.feature!.lost)
        .map((region) => {
          const shape = { outer: region.outer, holes: region.holes, feature: region.feature! };
          return carry ? carry(shape) : shape;
        });
      out = withFeatures(out, id, found, []);
    }
    made.push(id);
  }
  return { design: out, shapes: copied, parts: made };
}

/** The drawn shapes and the parts of a selection taken away, with their shapes, out of the steps too: one change. */
export function deleteSelection(project: Project, shapes: readonly number[], parts: readonly number[]): Project {
  let out = shapes.length > 0 ? removeShapes(project, [...shapes]) : project;
  for (const id of parts) out = removeModel(out, id);
  return out;
}

/**
 * What is asked before a selection is deleted, or null when nothing it holds is used by a step. Drawn shapes alone and one part alone
 * are asked of as ever; drawn shapes and parts together in one question.
 */
export function deleteQuestion(project: Project, shapes: readonly number[], parts: readonly number[]): string | null {
  const design = project.design;
  if (!design) return null;
  const models = partsIn(design, parts);
  const inUse = new Set(project.steps.flatMap((step) => step.regionIds));
  if (models.length === 0) {
    const used = shapes.filter((id) => inUse.has(id)).length;
    if (used === 0) return null;
    const emptied = emptiedSteps(project, [...shapes]);
    const consequence = emptied.length > 0 ? `${emptied.map((n) => `"${n}"`).join(" and ")} will have no shapes left and will be removed too.` : `${used === 1 ? "It" : "They"} will be taken out of ${used === 1 ? "it" : "them"}.`;
    return `${used} of these shapes ${used === 1 ? "is" : "are"} used by an inlay or operation. ${consequence} Delete?`;
  }
  // The steps that turn a part go with it, whether or not it has shapes.
  const turning = models.flatMap((model) => turningSteps(project.steps, model.id)).map((step) => `"${step.name}"`);
  const turnSays = (what: string) => (turning.length > 0 ? `${turning.join(" and ")} ${turning.length === 1 ? "turns" : "turn"} ${what} and will be removed too. ` : "");
  if (models.length === 1 && shapes.length === 0) {
    const losing = shapesLost(project, models[0].id);
    if (losing.length === 0 && turning.length === 0) return null;
    const emptied = losing.filter((step) => step.emptied).map((step) => `"${step.name}"`);
    const used = losing.reduce((sum, step) => sum + step.shapes.length, 0);
    const consequence = emptied.length > 0 ? `${emptied.join(" and ")} will have no shapes left and will be removed too.` : `${used === 1 ? "It" : "They"} will be taken out of ${losing.length === 1 ? "it" : "them"}.`;
    const shapesSay = used > 0 ? `${used} of its shapes ${used === 1 ? "is" : "are"} used by an inlay or operation. ${consequence} ` : "";
    return `${shapesSay}${turnSays("it")}Remove "${models[0].name}"?`;
  }
  const drawn = new Set(shapes.filter((id) => design.regions.some((region) => region.id === id && !heldByPart(design)(region))));
  const gone = new Set([...drawn, ...models.flatMap((model) => allShapesOf(design, model.id).map((region) => region.id))]);
  const used = [...gone].filter((id) => inUse.has(id)).length;
  if (used === 0 && turning.length === 0) return null;
  const emptied = project.steps.filter((step) => step.regionIds.length > 0 && step.regionIds.every((id) => gone.has(id))).map((step) => `"${step.name}"`);
  const touched = project.steps.filter((step) => step.regionIds.some((id) => gone.has(id))).length;
  const consequence = emptied.length > 0 ? `${emptied.join(" and ")} will have no shapes left and will be removed too.` : `${used === 1 ? "It" : "They"} will be taken out of ${touched === 1 ? "it" : "them"}.`;
  const shapesSay = used > 0 ? `${used} of the shapes ${used === 1 ? "is" : "are"} used by an inlay or operation. ${consequence} ` : "";
  return `${shapesSay}${turnSays("a part deleted here")}Delete ${selectionWords(design, [...drawn], parts)}?`;
}

/**
 * A part's size as it is said with its box: across, along and its height, mm. Turned by quarter turns, across and along are its
 * box's as it lies; turned by any other angle, its own, as it stands before it is turned.
 */
export function partSize(model: PlacedModel): [number, number, number] {
  const turn = model.turn ?? 0;
  if (turn % 90 !== 0) return [...model.size];
  const b = partBox(model);
  return [tidy(b[2] - b[0]), tidy(b[3] - b[1]), model.size[2]];
}

const round = (mm: number) => Math.round(mm * 100) / 100;

/** What is said beside a selected part's box: its name and its size. */
export function partCaption(model: PlacedModel): string {
  const [w, d, h] = partSize(model).map(round);
  return `${model.name} · ${w} × ${d} × ${h} mm`;
}

/** What is selected, in a few words: "3 shapes", "bracket.step", "bracket.step and 2 shapes", "2 parts and 1 shape". */
export function selectionWords(design: Design, shapes: readonly number[], parts: readonly number[]): string {
  const models = partsIn(design, parts);
  const drawn = shapes.length > 0 || models.length === 0 ? `${shapes.length} shape${shapes.length === 1 ? "" : "s"}` : "";
  const named = models.length === 1 ? models[0].name : models.length > 1 ? `${models.length} parts` : "";
  return [named, drawn].filter(Boolean).join(" and ");
}

/** Why a tool is greyed while a part is in the selection: what it is not for. */
export const SCALE_ONE_PART = "Scale one part at a time";
export const NOT_MIRRORED = "A part cannot be mirrored";
export const KEEP_ONLY_DRAWN = "Keep only is for drawn shapes";
export const LAYER_DRAWN = "A part stays on its own layer: Move to layer is for drawn shapes";
export const NO_PART = "For a part: select one";
export const ONE_PART = "One part at a time";
export const NOT_WITH_DRAWN = "Not with drawn shapes in the selection";
export const NOT_READ = "Not while its STEP file is not read";
export const WRITING = "Not while its shapes are being written";
export const ALREADY = "Already so";
export const TALLER = "Taller than the material";

/** The tools of the bar that a part in the selection greys, each with why; null where it does not. */
export interface PartGreyed {
  /** The Scale mode's fields and handle: for one part alone, as `turnXY`. */
  size: string | null;
  mirror: string | null;
  keep: string | null;
  toLayer: string | null;
  /** Turning a quarter about the stock's X or Y: for one part alone, whose STEP file is read and whose shapes are not being written. */
  turnXY: string | null;
  /** Centre Z, Flush with the material's top, Sit on the material's bottom, Z and Tall: for parts, greyed without one. */
  align: string | null;
}

/** What a selection greys of the bar: `shapes` drawn shapes and `parts` parts; for one part alone, whether its file is read and its shapes are being written. */
export function partGreyed(shapes: number, parts: number, one: { read: boolean; writing: boolean } = { read: true, writing: false }): PartGreyed {
  const part = parts > 0;
  const waits = one.writing ? WRITING : !one.read ? NOT_READ : null;
  return {
    size: !part ? null : parts > 1 || shapes > 0 ? SCALE_ONE_PART : waits,
    mirror: part ? NOT_MIRRORED : null,
    keep: part ? KEEP_ONLY_DRAWN : null,
    toLayer: part && shapes === 0 ? LAYER_DRAWN : null,
    turnXY: !part ? NO_PART : parts > 1 ? ONE_PART : shapes > 0 ? NOT_WITH_DRAWN : waits,
    align: part ? null : NO_PART,
  };
}

/** Why a deletion is refused: it would leave nothing on the stock. Said as before where the drawing has no part. */
export const NOTHING_LEFT = "This would leave nothing on the stock. To start over, replace the drawing.";
export const NO_SHAPES_LEFT = "This would leave the stock without shapes. To start over, replace the drawing.";

/**
 * Why deleting a selection is refused, or null where it is not: only when nothing would be left on the stock, no drawn shape and no
 * part. Every drawn shape may go while a part stays, and every part while a drawn shape does.
 */
export function deleteRefused(design: Design, shapes: readonly number[], parts: readonly number[]): string | null {
  const held = heldByPart(design);
  const chosen = new Set(shapes);
  const gone = new Set(partsIn(design, parts).map((model) => model.id));
  if (chosen.size === 0 && gone.size === 0) return null;
  const drawnLeft = design.regions.some((region) => !held(region) && !chosen.has(region.id));
  const partsLeft = (design.models ?? []).some((model) => !gone.has(model.id));
  if (drawnLeft || partsLeft) return null;
  return (design.models ?? []).length > 0 ? NOTHING_LEFT : NO_SHAPES_LEFT;
}

/**
 * What deleting a selection comes to, from the button, the key or the menu alike: refused, with why; or the question to ask first
 * (null for none) and the change, one step to undo.
 */
export function planDelete(project: Project, shapes: readonly number[], parts: readonly number[]): { refused: string } | { ask: string | null; update: (project: Project) => Project } | null {
  const design = project.design;
  const chosen = design ? partsIn(design, parts).map((model) => model.id) : [];
  if (!design || (shapes.length === 0 && chosen.length === 0)) return null;
  const refused = deleteRefused(design, shapes, chosen);
  if (refused) return { refused };
  const [drawn, models] = [[...shapes], chosen];
  return { ask: deleteQuestion(project, drawn, models), update: (p) => deleteSelection(p, drawn, models) };
}

/**
 * What of "Its file ▾" is greyed for one part, and why: writing its shapes needs its STEP file read, and nothing waits while they are
 * being written; a new version of the file can be brought for a part whose file is not read, which is how a missing file is mended.
 * The writing is "Write the shapes" for a part that has none yet.
 */
export function partFileGreyed(one: { read: boolean; writing: boolean; hasShapes: boolean }): { replace: string | null; write: string | null; writeLabel: string } {
  return {
    replace: one.writing ? WRITING : null,
    write: one.writing ? WRITING : !one.read ? NOT_READ : null,
    writeLabel: one.hasShapes ? "Write the shapes anew" : "Write the shapes",
  };
}

/** What a button greyed for `why` is called to a screen reader: what it does, and why it cannot now, as its title says on hover. */
export function greyedName(label: string, why: string | null | undefined): string {
  return why ? `${label}: not now. ${why}` : label;
}
