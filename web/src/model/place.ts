// Where a part goes when its model is first brought into a project. Free of
// the window, the reader and the core, so that it can be tested.

import type { Design, PlacedModel, Project, Up } from "../core/types";
import { stepsWithout } from "../state/arrange";
import { bodyOffset, bodyRange, bodySize } from "./bodies";
import { allShapesOf, carried, turningSteps, withoutFeatures } from "./features";
import type { ReadPart } from "./reader";
import { stanceOf, stoodBoxOf, type Stance } from "./stance";
import { thinnest } from "./turn";

/** The stock left round a part when the page is made from the part, mm: what a DXF, which has no page either, is given. */
export const PAGE_MARGIN = 5;

/**
 * The size of the box round a model as it stands with `up` up, from its size along the axes of its file: along x, along y and its
 * height. The six turns only change which axis is which, as the core's `Up::stand` has them.
 */
export function stoodSize([x, y, z]: readonly [number, number, number], up: Up): [number, number, number] {
  if (up === "+z" || up === "-z") return [x, y, z];
  if (up === "+y" || up === "-y") return [x, z, y];
  return [z, y, x];
}

/**
 * The size of the box round a part, or one body of it, as it stands: by its side up, and by its triangles where it is tilted.
 * `part` is what the reader made of the model.
 */
export function ownSize(part: Pick<ReadPart, "triangles" | "starts" | "size">, body: number | undefined, stance: Stance): [number, number, number] {
  if (!stance.tilt) return stoodSize(bodySize(part, body), stance.up);
  const box = stoodBoxOf(part.triangles, bodyRange(part, body) ?? [0, part.triangles.length / 9], stance);
  return box ? [box[1][0] - box[0][0], box[1][1] - box[0][1], box[1][2] - box[0][2]] : [0, 0, 0];
}

/** A model as it comes from the reader, as far as placing it needs it. */
export interface NewModel {
  fingerprint: string;
  /** The name of the file. */
  name: string;
  /** Its size along the file's x, y and z, mm. */
  size: readonly [number, number, number];
}

/**
 * A model placed in a drawing for the first time: stood on its thinnest side, on the stock's bottom, in the middle of the page. A
 * project without a drawing gets a page from the part, with a margin round it. Gives the drawing with the model in it, and the model.
 */
export function placeNew(model: NewModel, design: Design | null): { design: Design; placed: PlacedModel } {
  const up = thinnest(model.size);
  const size = stoodSize(model.size, up);
  const page: Design = design ?? { sourceName: model.name, width: size[0] + 2 * PAGE_MARGIN, height: size[1] + 2 * PAGE_MARGIN, scale: 1, mirror: false, regions: [] };
  const models = page.models ?? [];
  const placed: PlacedModel = {
    id: models.reduce((most, other) => Math.max(most, other.id), 0) + 1,
    fingerprint: model.fingerprint,
    name: model.name,
    up,
    // In the middle of the page. A part larger than the page then hangs over it evenly, which the core's checks say.
    at: [(page.width * page.scale - size[0]) / 2, (page.height * page.scale - size[1]) / 2],
    size,
  };
  return { design: { ...page, models: [...models, placed] }, placed };
}

// Changing where a part lies. Each change gives a new model and leaves the
// old one as it was; a change that changes nothing gives the same model back,
// so that it is no step to undo.

/** The furthest a part may lie from the stock's corner or be lifted, mm: what the core takes in a project. */
export const MOST_AWAY = 100_000;

/** The six sides a part can have up, as they are named to the user: by the view of the CAD program it was drawn in. */
export const SIDES: readonly { up: Up; name: string }[] = [
  { up: "+z", name: "Top (+Z)" },
  { up: "-z", name: "Bottom (−Z)" },
  { up: "-y", name: "Front (−Y)" },
  { up: "+y", name: "Back (+Y)" },
  { up: "+x", name: "Right (+X)" },
  { up: "-x", name: "Left (−X)" },
];

/** The side opposite to one: what is up when the part is turned over. */
export function opposite(up: Up): Up {
  return `${up[0] === "+" ? "-" : "+"}${up[1]}` as Up;
}

const tidy = (mm: number) => Math.round(mm * 1e6) / 1e6 + 0;

/** The box round a part as it lies: x0, y0, x1, y1. As the core's `PlacedModel::bounds`. */
function boxOf(model: PlacedModel): [number, number, number, number] {
  const turn = ((model.turn ?? 0) * Math.PI) / 180;
  const [sin, cos] = [Math.abs(Math.sin(turn)), Math.abs(Math.cos(turn))];
  const [x, y] = model.at;
  return [x, y, x + model.size[0] * cos + model.size[1] * sin, y + model.size[0] * sin + model.size[1] * cos];
}

/** A place along one axis as it is kept: tidy, and no further from the stock's corner than the core takes. */
const within = (mm: number) => tidy(Math.min(MOST_AWAY, Math.max(-MOST_AWAY, mm)));

/**
 * `after` moved so that the middle of its box is where that of `before` is: a part that is turned or stood anew stays where it
 * was, but for one at the very limit of what is kept, which stays within it.
 */
function inPlaceOf(before: PlacedModel, after: PlacedModel): PlacedModel {
  const [a, b] = [boxOf(before), boxOf(after)];
  return { ...after, at: [within(after.at[0] + (a[0] + a[2] - b[0] - b[2]) / 2), within(after.at[1] + (a[1] + a[3] - b[1] - b[3]) / 2)] };
}

/** A turn as it is kept: more than half a turn back and no more than half a turn on, degrees. */
export function tidyTurn(degrees: number): number {
  const turn = ((degrees % 360) + 360) % 360;
  return tidy(turn > 180 ? turn - 360 : turn);
}

/** The part with the corner of its box at `at`, in the stock's millimetres. */
export function movedTo(model: PlacedModel, at: readonly [number, number]): PlacedModel {
  // What is no number is no place.
  if (!Number.isFinite(at[0]) || !Number.isFinite(at[1])) return model;
  const to: [number, number] = [within(at[0]), within(at[1])];
  return to[0] === model.at[0] && to[1] === model.at[1] ? model : { ...model, at: to };
}

/** The part moved by so much. */
export function movedBy(model: PlacedModel, dx: number, dy: number): PlacedModel {
  return movedTo(model, [model.at[0] + dx, model.at[1] + dy]);
}

/** The part turned to `degrees` about the upright axis, anticlockwise seen from above, about the middle of its box. */
export function turnedTo(model: PlacedModel, degrees: number): PlacedModel {
  if (!Number.isFinite(degrees)) return model;
  const turn = tidyTurn(degrees);
  if (turn === (model.turn ?? 0)) return model;
  const { turn: _was, ...rest } = model;
  return inPlaceOf(model, turn === 0 ? rest : { ...rest, turn });
}

/**
 * The part stood with another side up, about the middle of its box, with no tilt. Its size is said anew, as it then stands. A
 * tilted part's size does not say the size of its file, so it needs `part`, what the reader made of the model, and fails
 * without it.
 */
export function stoodOn(model: PlacedModel, up: Up, part?: Pick<ReadPart, "triangles" | "starts" | "size">): PlacedModel {
  if (model.tilt) {
    if (!part) throw new Error(`"${model.name}" is tilted: its STEP file is needed to stand it on a side.`);
    const { tilt: _was, ...rest } = model;
    return inPlaceOf(model, { ...rest, up, size: ownSize(part, model.body, { up }) });
  }
  if (up === model.up) return model;
  // The six turns only change which axis is which, each back to what it was when done twice: so the size along the file's axes
  // is had from the size as the part stands by the same exchange.
  const file = stoodSize(model.size, model.up);
  return inPlaceOf(model, { ...model, up, size: stoodSize(file, up) });
}

/** The part lifted so far off the stock's bottom, mm. */
export function liftedTo(model: PlacedModel, mm: number): PlacedModel {
  if (!Number.isFinite(mm)) return model;
  const lift = tidy(Math.min(MOST_AWAY, Math.max(0, mm)));
  if (lift === (model.lift ?? 0)) return model;
  const { lift: _was, ...rest } = model;
  return lift === 0 ? rest : { ...rest, lift };
}

/** The part moved to the middle of the page. */
export function centredOn(model: PlacedModel, design: Pick<Design, "width" | "height" | "scale">): PlacedModel {
  const box = boxOf(model);
  return movedTo(model, [(design.width * design.scale - (box[2] - box[0])) / 2, (design.height * design.scale - (box[3] - box[1])) / 2]);
}

/**
 * The drawing with one of its parts moved, turned or lifted: its shapes are carried with it by the same motion, at once and without
 * the core. That is all it takes: a change of anything else, such as another side up or another body, which gives the part other
 * shapes, is refused with an error, since its shapes would be left where they were. Those changes go through `rewriteShapes`, which
 * writes the shapes anew. The same drawing when there is no such part, or the change changes nothing.
 */
export function withModel(design: Design, id: number, change: (model: PlacedModel) => PlacedModel): Design {
  const models = design.models ?? [];
  const at = models.findIndex((model) => model.id === id);
  if (at < 0) return design;
  const changed = change(models[at]);
  if (changed === models[at]) return design;
  if (!carriable(models[at], changed)) throw new Error("withModel moves, turns and lifts a part; another side, body or file goes through rewriteShapes, which writes its shapes anew.");
  return carried({ ...design, models: models.map((model, i) => (i === at ? changed : model)) }, models[at], changed);
}

/** True when `after` is `before` moved, turned about the upright axis or lifted and nothing more: what carrying its shapes follows. */
export function carriable(before: PlacedModel, after: PlacedModel): boolean {
  const rest = ({ at: _at, turn: _turn, lift: _lift, up: _up, tilt: _tilt, scale: _scale, ...other }: PlacedModel) => other;
  return stanceOf(before) === stanceOf(after) && JSON.stringify(rest(before)) === JSON.stringify(rest(after));
}

/** The drawing without one of its parts, its shapes and its layer. The model itself stays kept: taking the part away can be undone. */
export function withoutModel(design: Design, id: number): Design {
  const models = design.models ?? [];
  if (!models.some((model) => model.id === id)) return design;
  const { models: _all, ...rest } = withoutFeatures(design, id);
  const left = models.filter((model) => model.id !== id);
  return left.length > 0 ? { ...rest, models: left } : rest;
}

/**
 * The project without one of its parts: the part, its shapes and its layer go, and the steps lose those shapes, as when drawn shapes
 * are deleted; a step left without shapes goes too, and so does a step that turns the part. One step to undo, which brings them all
 * back. The same project when there is no such part.
 */
export function removeModel<P extends Pick<Project, "design" | "steps">>(project: P, id: number): P {
  if (!project.design) return project;
  const gone = new Set(allShapesOf(project.design, id).map((region) => region.id));
  const design = withoutModel(project.design, id);
  if (design === project.design) return project;
  const turning = new Set<Project["steps"][number]>(turningSteps(project.steps, id));
  const steps = turning.size > 0 ? project.steps.filter((step) => !turning.has(step)) : project.steps;
  return { ...project, design, steps: gone.size > 0 ? stepsWithout(steps, gone) : steps };
}

/** A project with its drawing changed. The same project when it has no drawing or the change changes nothing, so that it is no step to undo. */
export function inDrawing<P extends { design: Design | null }>(project: P, change: (design: Design) => Design): P {
  if (!project.design) return project;
  const design = change(project.design);
  return design === project.design ? project : { ...project, design };
}

/**
 * How far a part has been dragged, in the stock's millimetres: from where the press was to where the pointer is, both on the
 * screen, with `pixel` the millimetres one pixel of the screen shows. The screen's Y is down, the stock's up.
 */
export function draggedBy(from: readonly [number, number], to: readonly [number, number], pixel: number): [number, number] {
  if (!(pixel > 0)) return [0, 0];
  return [(to[0] - from[0]) * pixel + 0, -(to[1] - from[1]) * pixel + 0];
}

/**
 * The part made to be of one body of its file, counted from 0, or of all of them for no body. Its size is said anew, as that body
 * stands, and it is moved so that the body stays where it lay among the others: a part of all the bodies made to be of one has
 * that one where it was, and made to be of all again is where it was before. `part` is what the reader made of the model. Fails for
 * a body the file does not have.
 */
export function ofBody(model: PlacedModel, named: number | undefined, part: Pick<ReadPart, "triangles" | "starts" | "size">): PlacedModel {
  // The one body of a file is all of it: named or not, it is not written.
  const body = bodyRange(part, named) ? named : undefined;
  const size = ownSize(part, body, model);
  // A body that has nothing in it has no size, and a part without a size is none the core takes.
  if (size.some((mm) => !(mm > 0))) throw new Error("This body has nothing in it that can be placed.");
  // A tilted part's size is a sum, which the core's and the page's may end a hair apart.
  if (body === model.body && size.every((mm, i) => Math.abs(mm - model.size[i]) <= (model.tilt ? 1e-9 : 0))) return model;
  const [was, is] = [bodyOffset(part, model.body, model.up, model.turn, model.tilt), bodyOffset(part, body, model.up, model.turn, model.tilt)];
  const { body: _was, ...rest } = model;
  return { ...rest, ...(body === undefined ? {} : { body }), size, at: [within(model.at[0] - was[0] + is[0]), within(model.at[1] - was[1] + is[1])] };
}
