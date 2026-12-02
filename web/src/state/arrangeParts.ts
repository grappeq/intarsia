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

import type { Design, PlacedModel } from "../core/types";
import { partLayer } from "../model/features";
import { liftedTo, movedBy, withModel } from "../model/place";
import { centreOnBoard, heldByPart, modelBox, moveOnBoard, placedBox, type Box, type Placed } from "./arrange";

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

/** The box round a selection of drawn shapes and parts: left, bottom, width and height in the stock's millimetres. */
export function selectionBox(design: Design, shapes: readonly number[], parts: readonly number[]): Placed | null {
  const drawn = placedBox(design, [...shapes]);
  let box: Box | null = drawn ? [drawn.x, drawn.y, drawn.x + drawn.width, drawn.y + drawn.height] : null;
  for (const model of partsIn(design, parts)) {
    const b = modelBox(model);
    box = box ? [Math.min(box[0], b[0]), Math.min(box[1], b[1]), Math.max(box[2], b[2]), Math.max(box[3], b[3])] : b;
  }
  return box && { x: box[0], y: box[1], width: box[2] - box[0], height: box[3] - box[1] };
}

/** Moves the drawn shapes and the parts of a selection by so much, in the stock's millimetres, together: one change. A part carries its shapes. */
export function moveSelection(design: Design, shapes: readonly number[], parts: readonly number[], dx: number, dy: number): Design {
  let out = shapes.length > 0 ? moveOnBoard(design, [...shapes], dx, dy) : design;
  if (dx === 0 && dy === 0) return out;
  for (const model of partsIn(design, parts)) out = withModel(out, model.id, (m) => movedBy(m, dx, dy));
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

/** How far the bottom and the top of the selected parts are above the stock's bottom, all of them together, mm; null without a part. */
function heights(design: Design, parts: readonly number[]): [number, number] | null {
  const models = partsIn(design, parts);
  if (models.length === 0) return null;
  const bottom = Math.min(...models.map((model) => model.lift ?? 0));
  const top = Math.max(...models.map((model) => (model.lift ?? 0) + model.size[2]));
  return [bottom, top];
}

const tidy = (mm: number) => Math.round(mm * 1e6) / 1e6 + 0;

/**
 * Z of the selected parts: 0 at the stock's top and less below it, of their top, middle or bottom, all of them together. With the
 * bottom, a part that stands on the stock's bottom in stock `thickness` mm thick is at −`thickness`. Null without a part.
 */
export function selectionZ(design: Design, parts: readonly number[], thickness: number, ref: ZRef): number | null {
  const span = heights(design, parts);
  if (!span) return null;
  const at = ref === "bottom" ? span[0] : ref === "top" ? span[1] : (span[0] + span[1]) / 2;
  return tidy(at - thickness);
}

/** How tall the selected parts are together, from the lowest bottom to the highest top, mm; null without a part. */
export function selectionTall(design: Design, parts: readonly number[]): number | null {
  const span = heights(design, parts);
  return span && tidy(span[1] - span[0]);
}

/**
 * The selected parts raised or lowered so that their Z, of the point `ref`, is `z`: all by the same amount. They go no lower than
 * the stock's bottom: the lowest of them then sits on it, and the others keep their heights above it.
 */
export function withSelectionZ(design: Design, parts: readonly number[], thickness: number, ref: ZRef, z: number): Design {
  const now = selectionZ(design, parts, thickness, ref);
  const span = heights(design, parts);
  if (now === null || !span || !Number.isFinite(z)) return design;
  const by = Math.max(z - now, -span[0]);
  if (by === 0) return design;
  let out = design;
  for (const model of partsIn(design, parts)) out = withModel(out, model.id, (m) => liftedTo(m, (m.lift ?? 0) + by));
  return out;
}

/** Each selected part with its top at the stock's top, Z 0: one taller than the stock sits on its bottom. */
export function flushWithTop(design: Design, parts: readonly number[], thickness: number): Design {
  let out = design;
  for (const model of partsIn(design, parts)) out = withModel(out, model.id, (m) => liftedTo(m, thickness - m.size[2]));
  return out;
}

/** Each selected part sitting on the stock's bottom. */
export function sitOnBottom(design: Design, parts: readonly number[]): Design {
  let out = design;
  for (const model of partsIn(design, parts)) out = withModel(out, model.id, (m) => liftedTo(m, 0));
  return out;
}

/** The parts that can be selected whose boxes lie wholly inside a box in the stock's millimetres: left, bottom, right, top. */
export function partsInBox(design: Design, box: Box): number[] {
  return (design.models ?? [])
    .filter((model) => {
      const b = modelBox(model);
      return b[0] >= box[0] && b[1] >= box[1] && b[2] <= box[2] && b[3] <= box[3] && partPickable(design, model.id);
    })
    .map((model) => model.id);
}

/**
 * A part's size as it is said with its box: across, along and its height, mm. Turned by quarter turns, across and along are its
 * box's as it lies; turned by any other angle, its own, as it stands before it is turned.
 */
export function partSize(model: PlacedModel): [number, number, number] {
  const turn = model.turn ?? 0;
  if (turn % 90 !== 0) return [...model.size];
  const b = modelBox(model);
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
export const KEEPS_SIZE = "A part keeps its size";
export const KEEPS_SIZE_AND_HAND = "A part keeps its size and its hand";
export const KEEP_ONLY_DRAWN = "Keep only is for drawn shapes";
export const LAYER_DRAWN = "A part stays on its own layer: Move to layer is for drawn shapes";
export const NOT_YET = "Not for a part yet: see 3D models";
export const NO_PART = "For a part: select one";

/** The tools of the bar that a part in the selection greys, each with why; null where it does not. */
export interface PartGreyed {
  /** W and H typed, Scale by, the handles of the box. */
  size: string | null;
  mirror: string | null;
  keep: string | null;
  toLayer: string | null;
  copy: string | null;
  remove: string | null;
  turn: string | null;
  /** Flush with the stock's top, Sit on the stock's bottom, Z and Tall: for parts, greyed without one. */
  align: string | null;
}

/** What a selection of `shapes` drawn shapes and `parts` parts greys of the bar, for the part in it, or for want of one. */
export function partGreyed(shapes: number, parts: number): PartGreyed {
  const part = parts > 0;
  return {
    size: part ? KEEPS_SIZE : null,
    mirror: part ? KEEPS_SIZE_AND_HAND : null,
    keep: part ? KEEP_ONLY_DRAWN : null,
    toLayer: part && shapes === 0 ? LAYER_DRAWN : null,
    copy: part ? NOT_YET : null,
    remove: part ? NOT_YET : null,
    turn: part ? NOT_YET : null,
    align: part ? null : NO_PART,
  };
}
