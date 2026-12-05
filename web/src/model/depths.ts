// A depth typed for a shape of a step tied to the model (`fromModel.depths`): where the shape's cut ends in place of where the part
// has it end. Only a Pocket's and a Contour's shapes take one, and not a Pocket on a part's outline, whose levels are each cleared
// to their own floor. Free of the window and the core, so that it can be tested.

import type { Design, Feature, Project, ShapeCut, Step, Task } from "../core/types";
import coreValues from "../core/core-values.json";
import { fmt } from "../state/model";
import { tieOf, withTie } from "./tie";

/** How far past the stock's bottom a depth typed may go, mm: as far as a cut right through may. `FromModel::MOST_PAST` in the core. */
export const MOST_PAST: number = coreValues.fromModel.depths.mostPast;

/** A depth to the thousandth of a mm, as the G-code writes it and the core judges it: `FromModel::to_thousandths`. */
export const toThousandths = (depth: number): number => Math.round(depth * 1000) / 1000;

/** The deepest a depth may be typed in stock `thickness` mm thick, to the thousandth: `FromModel::deepest_typed`. */
export const deepestTyped = (thickness: number): number => toThousandths(thickness + MOST_PAST);

/** True where two depths are one to the thousandth of a mm, as the file cuts them. */
export const sameDepth = (a: number, b: number): boolean => toThousandths(a) === toThousandths(b);

/** Whether a depth, to the thousandth, may be typed in stock `thickness` mm thick: more than 0, at most 2 mm past the bottom. */
const allowed = (depth: number, thickness: number): boolean => Number.isFinite(depth) && toThousandths(depth) > 0 && toThousandths(depth) <= deepestTyped(thickness) + 1e-9;

/** A shape's id as the file has it, "12": not "12.0", "+12", "012" or "__proto__", which the file does not read. */
export const isShapeKey = (id: string): boolean => /^(0|[1-9]\d*)$/.test(id);

/** Why `id` is not a shape's id, in a sentence. */
export const notAShapeKey = (id: string): string => `"${id}" is not a shape id: give each shape's id as a whole number, as "12".`;

/** The depths typed for a step's shapes, by shape id. */
export const depthsOf = (step: Pick<Step, "task">): Record<string, number> => tieOf(step)?.depths ?? {};

/** True for a shape of a step of this type that a depth may be typed for: a Pocket's or a Contour's, not a Pocket's on the part's outline. */
export function takesDepth(type: Task["type"], feature: Pick<Feature, "kind"> | undefined): boolean {
  if (!feature) return false;
  return type === "contour" || (type === "pocket" && feature.kind !== "outline");
}

/**
 * The step with `depth` typed for shape `shape`, or with none: `depth` undefined, or the same as `own`, where the part alone ends
 * the cut, takes the entry out. The depth is kept to the thousandth. A step not tied is as it is. `depths` is left out of the step
 * where none is left, as the file has it. The same step where nothing changes, so that nothing need be done.
 */
export function withDepth(step: Step, shape: number, depth: number | undefined, own?: number | null): Step {
  const tie = tieOf(step);
  if (!tie) return step;
  const depths = { ...(tie.depths ?? {}) };
  const key = String(shape);
  if (depth === undefined || (own !== undefined && own !== null && sameDepth(depth, own))) {
    if (!Object.hasOwn(depths, key)) return step;
    delete depths[key];
  } else {
    const kept = toThousandths(depth);
    if (depths[key] === kept) return step;
    depths[key] = kept;
  }
  const { depths: _was, ...rest } = tie;
  return withTie(step, Object.keys(depths).length > 0 ? { ...rest, depths } : rest);
}

/** What a depth field holds: a depth to type, none (empty: the part's again), or why the text is not one. */
export type DepthTyped = { depth: number | undefined } | { refused: string };

/**
 * The text of a depth field read, in stock `thickness` mm thick: a number to the thousandth, more than 0 and at most 2 mm past
 * the bottom, or empty. Refused, in a short sentence.
 */
export function depthTyped(text: string, thickness: number): DepthTyped {
  const trimmed = text.trim().replace(",", ".");
  if (trimmed === "") return { depth: undefined };
  // Digits with a point, nothing else: not "1e1", "0x10" or "Infinity", which Number reads.
  const n = /^(\d+\.?\d*|\.\d+)$/.test(trimmed) ? Number(trimmed) : NaN;
  if (!allowed(n, thickness)) return { refused: `From more than 0 to ${fmt(deepestTyped(thickness))} mm.` };
  return { depth: toThousandths(n) };
}

/** What a depth field shows of `value`: to the thousandth, as the file cuts it. */
export const fieldText = (value: number): string => fmt(value);

/**
 * What a depth field shows once `depth` is typed in it, the part's own being `own`: the depth typed, to the thousandth, or the
 * part's own where that is what was typed or the field was emptied. `value`: what it showed, where the part has no depth.
 */
export function fieldShows(depth: number | undefined, own: number | null, value: number): string {
  return fieldText(depth === undefined || (own !== null && sameDepth(depth, own)) ? (own ?? value) : depth);
}

/** What a depth field does with its text when it is taken: on Enter, or on leaving it (`leaving`). */
export type FieldTaken = {
  /** What the field shows after. */
  text: string;
  /** Why the text is no depth, to show under the row; null where it is one. */
  refused: string | null;
  /** What was typed and the step with it, where it changes the step; absent where nothing is to be done. */
  change?: { depth: number | undefined; step: Step };
};

/**
 * What a depth field of `shape` does with `text` when taken, the step being `step`, the field having shown `shown`, the part's own
 * end being `own` and the row's number `value`: a depth that changes the step gives the step; the same depth as the step holds, or
 * as the field showed, gives none, so that nothing is done twice. A text that is no depth is refused in a sentence, and on leaving
 * the field it shows again what the step holds.
 */
export function fieldTaken(step: Step, shape: number, text: string, shown: string, own: number | null, value: number, thickness: number, leaving: boolean): FieldTaken {
  if (text.trim() === shown) return { text: shown, refused: null };
  const read = depthTyped(text, thickness);
  if ("refused" in read) return { text: leaving ? shown : text, refused: read.refused };
  const next = withDepth(step, shape, read.depth, own);
  return { text: fieldShows(read.depth, own, value), refused: null, ...(next !== step ? { change: { depth: read.depth, step: next } } : {}) };
}

/** The step with the depths typed for shapes it no longer holds taken out. The step itself where nothing changes. */
export function depthsHeld(step: Step, there: (id: number) => boolean = () => true): Step {
  const tie = tieOf(step);
  const depths = tie?.depths;
  if (!tie || !depths) return step;
  const kept = Object.entries(depths).filter(([id]) => step.regionIds.includes(Number(id)) && there(Number(id)));
  if (kept.length === Object.keys(depths).length) return step;
  const { depths: _was, ...rest } = tie;
  return withTie(step, kept.length > 0 ? { ...rest, depths: Object.fromEntries(kept) } : rest);
}

/**
 * The project with each tied step's depths held to the shapes it holds and the drawing has: for wherever a shape leaves a step or
 * the drawing, as its record and its levels are. The project itself where nothing changes.
 */
export function withDepthsPruned(project: Project): Project {
  const there = (id: number) => project.design?.regions.some((r) => r.id === id) ?? true;
  let changed = false;
  const steps = project.steps.map((step) => {
    const held = depthsHeld(step, there);
    if (held !== step) changed = true;
    return held;
  });
  return changed ? { ...project, steps } : project;
}

/**
 * Why the depths a step has typed cannot be, in a sentence, or null: each for a shape among the step's, a part's, of a Pocket or a
 * Contour and not a Pocket's on the part's outline, more than 0 and at most 2 mm past the bottom of stock `thickness` mm thick.
 */
export function depthsProblem(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined, thickness: number): string | null {
  const depths = depthsOf(step);
  const type = step.task.type;
  for (const [id, depth] of Object.entries(depths)) {
    if (type !== "pocket" && type !== "contour")
      return type === "drill"
        ? "A drilling takes each hole's depth from the part: it takes no depths typed."
        : "A chamfer shapes each edge as the part has it: it takes no depths typed.";
    const shape = Number(id);
    if (!isShapeKey(id)) return notAShapeKey(id);
    if (!step.regionIds.includes(shape)) return `Shape ${id} is not among the step's shapes: name it in shapeIds too.`;
    const feature = design?.regions.find((r) => r.id === shape)?.feature;
    if (!feature) return `Shape ${id} is not a part's shape: a depth is typed for a part's shape only.`;
    if (!takesDepth(type, feature))
      return `Shape ${id} is the part's outline, and a pocket on it clears each level to its own floor: pick the levels to clear, with levels.`;
    if (typeof depth !== "number" || !allowed(depth, thickness))
      return `The depth typed for shape ${id} must be a number more than 0 and at most ${fmt(deepestTyped(thickness))} mm, ${fmt(MOST_PAST)} mm past the stock's bottom.`;
  }
  return null;
}

/**
 * The step without the depths typed that are the part's own end, to the thousandth, as the core says it in `cuts`: such a depth
 * changes nothing, and the page keeps none. The step itself where none is.
 */
export function withOwnDepthsDropped(step: Step, cuts: readonly ShapeCut[]): Step {
  let out = step;
  for (const cut of cuts) {
    const typed = depthsOf(out)[String(cut.shape)];
    if (typed === undefined || !cut.part || cut.part.nothing || cut.partEnd === undefined) continue;
    if (sameDepth(typed, cut.partEnd)) out = withDepth(out, cut.shape, undefined);
  }
  return out;
}
