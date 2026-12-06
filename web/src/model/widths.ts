// A bevel's width typed for an edge of a chamfer tied to the model (`fromModel.widths`): how wide the bevel is cut, seen from above,
// in place of the part's. A bevelled edge takes one, and a plain edge, which the part has as no bevel at all: it is bevelled to the
// width typed for it, else to the step's own width (the task's `width`). A rounding is as wide as its bit's radius. Free of the
// window and the core, so that it can be tested.

import type { Design, EdgeShape, Feature, Project, ShapeCut, Step, Task } from "../core/types";
import { fmt } from "../state/model";
import { isShapeKey, notAShapeKey, sameDepth, toThousandths } from "./depths";
import { isPlainEdge } from "./features";
import { tieOf, withTie } from "./tie";

/** The most a width may be in the file, mm: `PlacedModel::MOST_LENGTH`, as every length of a part's. */
export const MOST_WIDTH = 100000;

/** The widths typed for a step's edges, by shape id. */
export const widthsOf = (step: Pick<Step, "task">): Record<string, number> => tieOf(step)?.widths ?? {};

/** True for a shape of a step of this type that a width may be typed for: a chamfer's edge, bevelled, plain or rounded (a rounding refuses one, in words). */
export function takesWidth(type: Task["type"], feature: Pick<Feature, "kind" | "edge"> | undefined): boolean {
  return type === "chamfer" && feature?.kind === "edge" && feature.edge !== undefined;
}

/** Why a rounded edge takes no width, in a short sentence: the field says it as it says a width that is no number. */
export const ROUNDED = "A rounding is as wide as its bit's radius: no width is typed for it.";

/**
 * The step with `width` typed for edge `shape`, or with none: `width` undefined, or the part's own `own`, takes the entry out. The
 * width is kept to the thousandth. A step not tied is as it is; `widths` is left out where none is left. The same step where nothing
 * changes.
 */
export function withWidth(step: Step, shape: number, width: number | undefined, own?: number | null): Step {
  const tie = tieOf(step);
  if (!tie) return step;
  // What is no width (not a number, endless, nothing or less to the thousandth) is not kept: the step stays as it is.
  if (width !== undefined && !isWidth(width)) return step;
  const widths = { ...(tie.widths ?? {}) };
  const key = String(shape);
  if (width === undefined || (own !== undefined && own !== null && sameDepth(width, own))) {
    if (!Object.hasOwn(widths, key)) return step;
    delete widths[key];
  } else {
    const kept = toThousandths(width);
    if (widths[key] === kept) return step;
    widths[key] = kept;
  }
  const { widths: _was, ...rest } = tie;
  return withTie(step, Object.keys(widths).length > 0 ? { ...rest, widths } : rest);
}

/** True for a number that is a width: finite and more than 0 to the thousandth. */
const isWidth = (width: unknown): width is number => typeof width === "number" && Number.isFinite(width) && toThousandths(width) > 0;

/** The most a bevel may be typed, mm, and what holds it there: its foot at the stock's bottom, or the stock's longer side. */
export interface WidthMost {
  most: number;
  by: "bottom" | "stock";
}

/**
 * The widest a bevel may be typed, as the core has it (`widest_bevel`): from its top `start` mm below the stock's, `angle` degrees off
 * upright, its foot no lower than the stock's bottom, `thickness` down, and no wider than the stock's longer side, `longest`; down to
 * the thousandth.
 */
export function widthMost(thickness: number, start: number, angle: number, longest: number): WidthMost {
  const down = Math.max(0, thickness - start) * Math.tan((angle * Math.PI) / 180);
  const most = Math.max(0, Math.min(down, longest));
  return { most: Math.floor(most * 1000 + 1e-6) / 1000, by: down <= longest ? "bottom" : "stock" };
}

/** The field's word for a width past `most`. */
export const pastMostWords = (most: WidthMost): string =>
  most.by === "bottom" ? `At most ${fmt(most.most)} mm: wider, the bevel's foot goes below the stock's bottom.` : `At most ${fmt(most.most)} mm: no wider than the stock.`;

/** What a width field holds: a width to type, none (empty: the part's again), or why the text is not one. */
export type WidthTyped = { width: number | undefined } | { refused: string };

/**
 * The text of a width field read, of an edge `edge`: a number to the thousandth, more than 0, at most `most` where given, or empty.
 * Refused, in a short sentence; any for a rounding.
 */
export function widthTyped(text: string, edge: Pick<EdgeShape, "angle">, most?: WidthMost): WidthTyped {
  const trimmed = text.trim().replace(",", ".");
  if (trimmed === "") return { width: undefined };
  if (edge.angle === undefined) return { refused: ROUNDED };
  const n = /^(\d+\.?\d*|\.\d+)$/.test(trimmed) ? Number(trimmed) : NaN;
  if (!Number.isFinite(n) || toThousandths(n) <= 0 || n > MOST_WIDTH) return { refused: `More than 0 mm, at most ${fmt(MOST_WIDTH)}.` };
  if (most && toThousandths(n) > most.most) return { refused: pastMostWords(most) };
  return { width: toThousandths(n) };
}

/** What a width field does with its text when it is taken: as a depth field's (`FieldTaken`). */
export interface WidthTaken {
  text: string;
  refused: string | null;
  change?: { width: number | undefined; step: Step };
}

/**
 * What the width field of edge `shape` does with `text` when taken, the field having shown `shown` and the part's own width being
 * `own`: a width that changes the step gives the step; the same as the field showed gives none. A text that is no width is refused in
 * a sentence, and on leaving the field it shows again what the step holds.
 */
export function widthTaken(step: Step, shape: number, text: string, shown: string, edge: Pick<EdgeShape, "angle" | "width">, leaving: boolean, most?: WidthMost): WidthTaken {
  if (text.trim() === shown) return { text: shown, refused: null };
  const read = widthTyped(text, edge, most);
  if ("refused" in read) return { text: leaving ? shown : text, refused: read.refused };
  const next = withWidth(step, shape, read.width, edge.width);
  const showing = read.width === undefined || sameDepth(read.width, edge.width) ? edge.width : read.width;
  return { text: fmt(showing), refused: null, ...(next !== step ? { change: { width: read.width, step: next } } : {}) };
}

/** The step with the widths typed for shapes it no longer holds, or the drawing has not, taken out. The step itself where nothing changes. */
export function widthsHeld(step: Step, there: (id: number) => boolean = () => true): Step {
  const tie = tieOf(step);
  const widths = tie?.widths;
  if (!tie || !widths) return step;
  const kept = Object.entries(widths).filter(([id]) => step.regionIds.includes(Number(id)) && there(Number(id)));
  if (kept.length === Object.keys(widths).length) return step;
  const { widths: _was, ...rest } = tie;
  return withTie(step, kept.length > 0 ? { ...rest, widths: Object.fromEntries(kept) } : rest);
}

/** The project with each tied step's widths held to the shapes it holds and the drawing has, as its depths are. The project itself where nothing changes. */
export function withWidthsPruned(project: Project): Project {
  const there = (id: number) => project.design?.regions.some((r) => r.id === id) ?? true;
  let changed = false;
  const steps = project.steps.map((step) => {
    const held = widthsHeld(step, there);
    if (held !== step) changed = true;
    return held;
  });
  return changed ? { ...project, steps } : project;
}

/**
 * The width of the step's own a chamfer bevels its plain edges to where none is typed for one: the task's `width`, to the thousandth
 * as the core takes it. Undefined for a step that is no chamfer.
 */
export const stepWidth = (step: Pick<Step, "task">): number | undefined => (step.task.type === "chamfer" ? toThousandths(step.task.width) : undefined);

/**
 * What a width typed for an edge is held against, and given back by the row's button: of a bevelled edge the part's own width; of a
 * plain edge, which the part has as none, the step's (`stepWidth`).
 */
export function ownWidth(step: Pick<Step, "task">, edge: Pick<EdgeShape, "width" | "angle" | "radius">): number {
  return isPlainEdge({ kind: "edge", edge: edge as EdgeShape }) ? (stepWidth(step) ?? 0) : edge.width;
}

/**
 * Why the widths a step has typed cannot be, in a sentence, or null: each for a shape among the step's, a part's bevelled or plain
 * edge, of a chamfer, more than 0 to the thousandth and at most 100000 mm; given the stock's `thickness`, no wider than keeps the
 * bevel's foot above the stock's bottom and no wider than the stock, as the core refuses it. A plain edge has no slope of its own: it
 * is held so only where `plainAngle` says the angle off upright the step's bit bevels it at (`plainCutOf`), and not at all where a
 * corner-rounding bit rounds it, whatever is typed.
 */
export function widthsProblem(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined, thickness?: number, plainAngle?: number | null): string | null {
  for (const [id, width] of Object.entries(widthsOf(step))) {
    if (step.task.type !== "chamfer") return "Only a chamfer takes a bevel's width typed.";
    if (!isShapeKey(id)) return notAShapeKey(id);
    const shape = Number(id);
    if (!step.regionIds.includes(shape)) return `Shape ${id} is not among the step's shapes: name it in shapeIds too.`;
    const feature = design?.regions.find((r) => r.id === shape)?.feature;
    if (!feature?.edge || feature.kind !== "edge") return `Shape ${id} is not a part's edge: a width is typed for a bevelled or plain edge only.`;
    const plain = isPlainEdge(feature);
    if (feature.edge.angle === undefined && !plain) return `Shape ${id} is rounded: a rounding is as wide as its bit's radius, and takes no width typed.`;
    if (!isWidth(width) || width > MOST_WIDTH) return `The width typed for shape ${id} must be a number more than 0 and at most ${fmt(MOST_WIDTH)} mm.`;
    const angle = plain ? (plainAngle ?? undefined) : feature.edge.angle;
    if (thickness !== undefined && design && angle !== undefined) {
      const start = Math.max(0, thickness - (feature.top ?? thickness));
      const most = widthMost(thickness, start, angle, Math.max(design.width, design.height) * design.scale);
      if (toThousandths(width) > most.most)
        return most.by === "bottom"
          ? `The width typed for shape ${id}, ${fmt(width)} mm, would take its bevel's foot below the stock's bottom: type at most ${fmt(most.most)} mm.`
          : `The width typed for shape ${id}, ${fmt(width)} mm, is wider than the stock: type at most ${fmt(most.most)} mm.`;
    }
  }
  return null;
}

/** The width a bevel is cut to: the width typed for it, else the part's; of a plain edge, else the step's (`ownWidth`). */
export function widthCut(step: Pick<Step, "task">, shape: number, edge: Pick<EdgeShape, "width" | "angle" | "radius">): number {
  return widthsOf(step)[String(shape)] ?? ownWidth(step, edge);
}

/**
 * The step without the widths typed that are their edge's own, to the thousandth (`ownWidth`: the part's, or of a plain edge the
 * step's): such a width changes nothing, and the page keeps none. The step itself where none is.
 */
export function withOwnWidthsDropped(step: Step, design: Design | null | undefined): Step {
  let out = step;
  for (const [id, width] of Object.entries(widthsOf(step))) {
    const edge = design?.regions.find((r) => r.id === Number(id))?.feature?.edge;
    if (edge && sameDepth(width, ownWidth(step, edge))) out = withWidth(out, Number(id), undefined);
  }
  return out;
}

/**
 * The project with each tied chamfer's widths typed that are now their edge's own dropped (`withOwnWidthsDropped`): a plain edge's
 * typed as the step's width it now has is none kept, whoever changed that width. The project itself where nothing changes.
 */
export function withOwnWidthsPruned(project: Project): Project {
  let changed = false;
  const steps = project.steps.map((step) => {
    if (step.task.type !== "chamfer" || Object.keys(widthsOf(step)).length === 0) return step;
    const kept = withOwnWidthsDropped(step, project.design);
    if (kept !== step) changed = true;
    return kept;
  });
  return changed ? { ...project, steps } : project;
}

/**
 * Whether a chamfer's widths typed still hold after its own width or its bit changed, or one was typed: why one cannot be now
 * (`widthsProblem`, at the slope `plainAngle` the bit bevels a plain edge at, none for a rounding), and the step without those that
 * are now their edge's own.
 */
export function widthsAfter(step: Step, design: Design | null | undefined, thickness: number, plainAngle: number | null): { step: Step; problem: string | null } {
  return { step: withOwnWidthsDropped(step, design), problem: widthsProblem(step, design, thickness, plainAngle) };
}

/** The step's own width for its plain edges, as its field shows it: the most it may be, where known, and why it is not used, or null. */
export interface PlainField {
  /** The least of what the core says each plain edge that takes the step's width may be bevelled to (`ShapeCut.widest`); null where none is said. */
  most: number | null;
  /** Why the field is not used, in a few words: a corner-rounding bit rounds each plain edge to its radius. Null where it is used. */
  off: string | null;
}

/** What the field says while a corner-rounding bit is chosen. */
export const PLAIN_ROUNDED = "Not used: the corner-rounding bit rounds each plain edge to its radius.";

/**
 * The field of a chamfer tied to the model for the width of its plain edges, or null where it has none: a step that holds no plain
 * edge of a part, lost or not, has no such field. `cuts`: the core's, where known; `rounding`: the step's bit is a corner-rounding bit.
 */
export function plainField(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined, cuts: readonly Pick<ShapeCut, "shape" | "widthFrom" | "widest">[] | null, rounding: boolean): PlainField | null {
  if (step.task.type !== "chamfer" || !tieOf(step) || !design) return null;
  const features = new Map(design.regions.map((r) => [r.id, r.feature]));
  const plain = new Set(step.regionIds.filter((id) => isPlainEdge(features.get(id)) && !features.get(id)?.lost));
  if (plain.size === 0) return null;
  const limits = (cuts ?? []).filter((cut) => plain.has(cut.shape) && cut.widthFrom === "step" && cut.widest !== undefined).map((cut) => cut.widest!);
  return { most: limits.length > 0 ? Math.min(...limits) : null, off: rounding ? PLAIN_ROUNDED : null };
}
