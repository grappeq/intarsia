// What a press on the drawing does while it is edited: what it takes, what
// the drag after it does, what letting go does, and what a box dragged over
// the drawing selects. Pure functions, so that the drawing's own handlers only
// read the pointer and hand these the rest.

import type { Design } from "../core/types";
import { heldByPart, shapesInBox, type Box } from "./arrange";
import { partOfShape, partPickable, partsIn, partsInBox } from "./arrangeParts";
import type { Action } from "./store";

/** What a press takes: a drawn shape by its id, or a part as a whole by its model's id. */
export interface Pressed {
  id: number;
  part: boolean;
}

/**
 * What a press takes while the drawing is edited: a part when it is on the part's outline or name (`part`, the model's id), or on
 * one of its shapes (`region`); a drawn shape when it is on one. A part whose layer is hidden takes nothing, and nor does its
 * outline: the press is then on what lies under it. Null for the empty stock.
 */
export function pressedOn(design: Design, region: number | null, part: number | null): Pressed | null {
  if (part !== null) return partPickable(design, part) ? { id: part, part: true } : null;
  if (region === null) return null;
  const of = partOfShape(design, region);
  if (of !== null) return partPickable(design, of) ? { id: of, part: true } : null;
  return { id: region, part: false };
}

/** The click on what a press took: a shape, or a part as a whole; with `add`, added to the selection or taken out of it. */
export function clickOf(pressed: Pressed, add?: boolean): Action {
  return pressed.part ? { type: "clickPart", id: pressed.id, add } : { type: "clickRegion", id: pressed.id, add };
}

/** A press on a shape or a part, held until it is let go: whether Shift (or Ctrl) was held, and whether what it took was selected. */
export interface Hold {
  on: Pressed;
  add: boolean;
  was: boolean;
}

/** A press on a shape or a part: what it holds. Nothing is selected until it is let go unmoved. */
export function pressHold(on: Pressed, add: boolean, selection: readonly number[], parts: readonly number[]): Hold {
  return { on, add, was: on.part ? parts.includes(on.id) : selection.includes(on.id) };
}

/**
 * What a press that has become a drag drags: the selection, where a mode drags it (`drags`) and the drag began on what was selected
 * already. Every other drag draws a box to select with.
 */
export function pressDrags(hold: Hold, drags: boolean): "selection" | "box" {
  return drags && hold.was ? "selection" : "box";
}

/** Letting go of a press that has not moved, a click: what was pressed is selected alone, or with Shift added or taken away. */
export function pressUp(hold: Hold): Action[] {
  return [clickOf(hold.on, hold.add || undefined)];
}

/** A box dragged, `band`, in the picture's own millimetres (Y down from the stock's top), in the stock's millimetres and in the drawing's own. */
function bandBoxes(design: Design, band: readonly [number, number, number, number]): { stock: Box; own: Box } {
  const height = design.height * design.scale;
  const [x0, y0, x1, y1] = band;
  const stock: Box = [Math.min(x0, x1), height - Math.max(y0, y1), Math.max(x0, x1), height - Math.min(y0, y1)];
  const s = design.scale;
  const xs = [stock[0], stock[2]].map((x) => (design.mirror ? design.width - x / s : x / s));
  return { stock, own: [Math.min(...xs), stock[1] / s, Math.max(...xs), stock[3] / s] };
}

/** The shapes that lie wholly in a box dragged while shapes are picked, a part's as any other: `band` as `bandPicks` has it. */
export function bandShapes(design: Design, band: readonly [number, number, number, number]): number[] {
  return shapesInBox(design, bandBoxes(design, band).own);
}

/**
 * What a box dragged on the empty stock selects. `band` is the box in the picture's own millimetres (left to right, Y down from the
 * stock's top, the stock `height` of the picture tall): the stock's millimetres but for Y, which runs the other way. Drawn shapes are
 * found in the drawing's own millimetres, which a drawing that is scaled or mirrored has otherwise; parts in the stock's. A drawn
 * shape is taken when its outline lies wholly inside, a part when its whole box does; a part's shapes are not taken by themselves.
 * With `add`, what is found joins the selection.
 */
export function bandPicks(
  design: Design,
  band: readonly [number, number, number, number],
  add: boolean,
  selection: readonly number[],
  parts: readonly number[],
): { ids: number[]; parts: number[] } {
  const { stock, own } = bandBoxes(design, band);
  const held = heldByPart(design);
  const byId = new Map(design.regions.map((region) => [region.id, region]));
  const shapes = shapesInBox(design, own).filter((id) => !held(byId.get(id)!));
  const found = partsInBox(design, stock);
  const kept = partsIn(design, parts).map((model) => model.id);
  return add ? { ids: [...new Set([...selection, ...shapes])], parts: [...new Set([...kept, ...found])] } : { ids: shapes, parts: found };
}
