// A bevel's width typed for an edge of a chamfer tied to the model (`fromModel.widths`): how wide the bevel is cut, seen from above,
// in place of the part's. Only a bevelled edge takes one: a rounding is as wide as its bit's radius. Free of the window and the core,
// so that it can be tested.

import type { Design, EdgeShape, Feature, Project, Step, Task } from "../core/types";
import { fmt } from "../state/model";
import { isShapeKey, notAShapeKey, sameDepth, toThousandths } from "./depths";
import { tieOf, withTie } from "./tie";

/** The most a width may be in the file, mm: `PlacedModel::MOST_LENGTH`, as every length of a part's. */
export const MOST_WIDTH = 100000;

/** The widths typed for a step's edges, by shape id. */
export const widthsOf = (step: Pick<Step, "task">): Record<string, number> => tieOf(step)?.widths ?? {};

/** True for a shape of a step of this type that a width may be typed for: a chamfer's edge, bevelled or rounded (a rounding refuses one, in words). */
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
 * Why the widths a step has typed cannot be, in a sentence, or null: each for a shape among the step's, a part's bevelled edge, of a
 * chamfer, more than 0 to the thousandth and at most 100000 mm; given the stock's `thickness`, no wider than keeps the bevel's foot
 * above the stock's bottom and no wider than the stock, as the core refuses it.
 */
export function widthsProblem(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined, thickness?: number): string | null {
  for (const [id, width] of Object.entries(widthsOf(step))) {
    if (step.task.type !== "chamfer") return "Only a chamfer takes a bevel's width typed.";
    if (!isShapeKey(id)) return notAShapeKey(id);
    const shape = Number(id);
    if (!step.regionIds.includes(shape)) return `Shape ${id} is not among the step's shapes: name it in shapeIds too.`;
    const feature = design?.regions.find((r) => r.id === shape)?.feature;
    if (!feature?.edge || feature.kind !== "edge") return `Shape ${id} is not a part's edge: a width is typed for a bevelled edge only.`;
    if (feature.edge.angle === undefined) return `Shape ${id} is rounded: a rounding is as wide as its bit's radius, and takes no width typed.`;
    if (!isWidth(width) || width > MOST_WIDTH) return `The width typed for shape ${id} must be a number more than 0 and at most ${fmt(MOST_WIDTH)} mm.`;
    if (thickness !== undefined && design) {
      const start = Math.max(0, thickness - (feature.top ?? thickness));
      const most = widthMost(thickness, start, feature.edge.angle, Math.max(design.width, design.height) * design.scale);
      if (toThousandths(width) > most.most)
        return most.by === "bottom"
          ? `The width typed for shape ${id}, ${fmt(width)} mm, would take its bevel's foot below the stock's bottom: type at most ${fmt(most.most)} mm.`
          : `The width typed for shape ${id}, ${fmt(width)} mm, is wider than the stock: type at most ${fmt(most.most)} mm.`;
    }
  }
  return null;
}

/** The width an edge is cut to: the width typed for it, else the part's. */
export function widthCut(step: Pick<Step, "task">, shape: number, edge: Pick<EdgeShape, "width">): number {
  return widthsOf(step)[String(shape)] ?? edge.width;
}

/** The step without the widths typed that are the part's own, to the thousandth: such a width changes nothing, and the page keeps none. The step itself where none is. */
export function withOwnWidthsDropped(step: Step, design: Design | null | undefined): Step {
  let out = step;
  for (const [id, width] of Object.entries(widthsOf(step))) {
    const edge = design?.regions.find((r) => r.id === Number(id))?.feature?.edge;
    if (edge && sameDepth(width, edge.width)) out = withWidth(out, Number(id), undefined);
  }
  return out;
}
