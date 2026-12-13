// A depth typed for a shape of a step tied to the model (`fromModel.depths`): where the shape's cut ends in place of where the part
// has it end; and a start typed (`fromModel.starts`), where it begins. Only a Pocket's, a Contour's and a drilling's shapes take
// either, and not a Pocket on a part's outline, whose levels each have their own start and end (`fromModel.levelCuts`) and are
// cleared to their own floor. Free of the window and the core, so that it can be tested.

import type { Design, Feature, LevelEnds, Project, ShapeCut, Step, Task } from "../core/types";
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

/** True for a shape of a step of this type that a depth may be typed for: a Pocket's, a Contour's or a drilling's, not a Pocket's on the part's outline. */
export function takesDepth(type: Task["type"], feature: Pick<Feature, "kind"> | undefined): boolean {
  if (!feature) return false;
  return type === "contour" || type === "drill" || type === "thread" || (type === "pocket" && feature.kind !== "outline");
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

/** What a field says of text that is no number at all. */
export const NOT_A_NUMBER = "Type a number in mm.";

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
  if (/^-\s*\.?\d/.test(trimmed)) return { refused: "To must be more than 0." };
  if (Number.isNaN(n)) return { refused: NOT_A_NUMBER };
  if (!allowed(n, thickness)) return { refused: toThousandths(n) <= 0 ? "To must be more than 0." : `To can be at most ${fmt(deepestTyped(thickness))} mm.` };
  return { depth: toThousandths(n) };
}

/**
 * The step with what is typed for shapes it no longer holds taken out: their depths, their starts, and the starts and ends typed
 * for the levels of an outline it no longer holds, or of a level it no longer picks. The step itself where nothing changes.
 */
export function depthsHeld(step: Step, there: (id: number) => boolean = () => true): Step {
  const tie = tieOf(step);
  if (!tie || (!tie.depths && !tie.starts && !tie.levelCuts)) return step;
  const held = (id: string) => step.regionIds.includes(Number(id)) && there(Number(id));
  const next = { ...tie };
  let changed = false;
  for (const field of ["depths", "starts"] as const) {
    const typed = tie[field];
    if (!typed) continue;
    const kept = Object.entries(typed).filter(([id]) => held(id));
    if (kept.length === Object.keys(typed).length) continue;
    changed = true;
    if (kept.length > 0) next[field] = Object.fromEntries(kept);
    else delete next[field];
  }
  if (tie.levelCuts) {
    const kept: Record<string, Record<string, LevelEnds>> = {};
    for (const [id, levels] of Object.entries(tie.levelCuts)) {
      if (!held(id)) continue;
      // Of an outline with levels picked: those picked only.
      const picked = tie.levels?.[id];
      const keys = Object.entries(levels).filter(([key]) => !picked || picked.includes(key));
      if (keys.length > 0) kept[id] = Object.fromEntries(keys);
    }
    const count = (all: Record<string, Record<string, LevelEnds>>) => Object.values(all).reduce((sum, levels) => sum + Object.keys(levels).length, 0);
    if (count(kept) !== count(tie.levelCuts) || Object.keys(kept).length !== Object.keys(tie.levelCuts).length) {
      changed = true;
      if (Object.keys(kept).length > 0) next.levelCuts = kept;
      else delete next.levelCuts;
    }
  }
  return changed ? withTie(step, next) : step;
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
 * Why the depths a step has typed cannot be, in a sentence, or null: each for a shape among the step's, a part's, of a Pocket, a
 * Contour or a drilling and not a Pocket's on the part's outline, more than 0 and at most 2 mm past the bottom of stock `thickness` mm thick.
 */
export function depthsProblem(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined, thickness: number): string | null {
  const depths = depthsOf(step);
  const type = step.task.type;
  for (const [id, depth] of Object.entries(depths)) {
    if (type !== "pocket" && type !== "contour" && type !== "drill" && type !== "thread") return "A chamfer shapes each edge from its own top: it takes no depths typed. Type a bevel's width instead.";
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

/** The starts typed for a step's shapes, by shape id. */
export const startsOf = (step: Pick<Step, "task">): Record<string, number> => tieOf(step)?.starts ?? {};

/** The starts and ends typed for the levels of a step's outlines, by outline id and level key. */
export const levelCutsOf = (step: Pick<Step, "task">): Record<string, Record<string, LevelEnds>> => tieOf(step)?.levelCuts ?? {};

/** Whether a start, to the thousandth, may be typed in stock `thickness` mm thick: 0 or more, and under the stock's thickness. */
const startAllowed = (start: number, thickness: number): boolean => Number.isFinite(start) && toThousandths(start) >= 0 && toThousandths(start) < toThousandths(thickness);

/** The most a start may be typed, to the thousandth: just under the stock's thickness, so the least a cut may have to cut. */
export const startWords = (thickness: number): string => `From 0 to under ${fmt(thickness)} mm.`;

/**
 * The text of a From field read, in stock `thickness` mm thick: a number to the thousandth, 0 up to under the stock's thickness, or
 * empty. Refused, in a short sentence.
 */
export function startTyped(text: string, thickness: number): DepthTyped {
  const trimmed = text.trim().replace(",", ".");
  if (trimmed === "") return { depth: undefined };
  const n = /^(\d+\.?\d*|\.\d+)$/.test(trimmed) ? Number(trimmed) : NaN;
  if (/^-\s*\.?\d/.test(trimmed)) return { refused: "From can't be below 0." };
  if (Number.isNaN(n)) return { refused: NOT_A_NUMBER };
  if (!startAllowed(n, thickness)) return { refused: `From must be less than ${fmt(thickness)} mm.` };
  return { depth: toThousandths(n) };
}

/** Which of a cut's two ends: where it starts (`starts`, a level's `start`) or where it ends (`depths`, a level's `depth`). */
export type End = "start" | "depth";

/** A shape of a step, or of an outline one of its levels, by its key: what a start or an end is typed for. */
export interface Member {
  shape: number;
  key?: string;
}

/**
 * The step with `value` typed for one end of `member`, or with none: `value` undefined, or the same as `own`, where the part alone
 * has it so, takes the entry out. Kept to the thousandth. A level's entry holds both its ends and goes with the last of them; a
 * step's `starts`, `depths` and `levelCuts` are left out where empty, as the file has them. The same step where nothing changes.
 */
export function withEnd(step: Step, member: Member, end: End, value: number | undefined, own?: number | null): Step {
  const tie = tieOf(step);
  if (!tie) return step;
  const none = value === undefined || (own !== undefined && own !== null && sameDepth(value, own));
  const kept = none ? undefined : toThousandths(value);
  if (member.key === undefined) {
    const field = end === "start" ? "starts" : "depths";
    const typed = { ...(tie[field] ?? {}) };
    const id = String(member.shape);
    if (kept === undefined) {
      if (!Object.hasOwn(typed, id)) return step;
      delete typed[id];
    } else {
      if (typed[id] === kept) return step;
      typed[id] = kept;
    }
    const { [field]: _was, ...rest } = tie;
    return withTie(step, Object.keys(typed).length > 0 ? { ...rest, [field]: typed } : rest);
  }
  const id = String(member.shape);
  const outlines = { ...(tie.levelCuts ?? {}) };
  const levels = { ...(outlines[id] ?? {}) };
  const entry: LevelEnds = { ...(levels[member.key] ?? {}) };
  if (kept === undefined) {
    if (entry[end] === undefined) return step;
    delete entry[end];
  } else {
    if (entry[end] === kept) return step;
    entry[end] = kept;
  }
  if (entry.start === undefined && entry.depth === undefined) delete levels[member.key];
  else levels[member.key] = entry;
  if (Object.keys(levels).length > 0) outlines[id] = levels;
  else delete outlines[id];
  const { levelCuts: _was, ...rest } = tie;
  return withTie(step, Object.keys(outlines).length > 0 ? { ...rest, levelCuts: outlines } : rest);
}

/** The start or end typed for a member, or undefined where none is. */
export function endTyped(step: Step, member: Member, end: End): number | undefined {
  if (member.key !== undefined) return levelCutsOf(step)[String(member.shape)]?.[member.key]?.[end];
  return (end === "start" ? startsOf(step) : depthsOf(step))[String(member.shape)];
}

/**
 * The step with `value` typed for one end of each of `members`, as one change: a number that is the member's own (`owns`, in the
 * members' order) is none typed for it. The same step where nothing changes.
 */
export function withGroupEnd(step: Step, members: readonly Member[], end: End, value: number | undefined, owns: readonly (number | null)[]): Step {
  return members.reduce((out, member, n) => withEnd(out, member, end, value, owns[n]), step);
}

/**
 * The step without the starts and ends typed that are the part's own, to the thousandth, as the core says it in `cuts` (`part`):
 * such a number changes nothing, and the page keeps none. A level's too, from its `levels`. The step itself where none is.
 */
export function withOwnDepthsDropped(step: Step, cuts: readonly ShapeCut[]): Step {
  let out = step;
  for (const cut of cuts) {
    if (cut.part && !cut.part.nothing) {
      const member = { shape: cut.shape };
      const [start, depth] = [endTyped(out, member, "start"), endTyped(out, member, "depth")];
      if (start !== undefined && sameDepth(start, cut.part.start)) out = withEnd(out, member, "start", undefined);
      if (depth !== undefined && cut.partEnd !== undefined && sameDepth(depth, cut.partEnd)) out = withEnd(out, member, "depth", undefined);
    }
    for (const level of cut.levels ?? []) {
      const part = level.part;
      if (!part || part.nothing) continue;
      const member = { shape: cut.shape, key: level.key };
      const [start, depth] = [endTyped(out, member, "start"), endTyped(out, member, "depth")];
      if (start !== undefined && sameDepth(start, part.start)) out = withEnd(out, member, "start", undefined);
      if (depth !== undefined && part.depth !== null && sameDepth(depth, part.depth)) out = withEnd(out, member, "depth", undefined);
    }
  }
  return out;
}

/**
 * Why the starts a step has typed cannot be, in a sentence, or null: each for a shape among the step's, a part's, of a Pocket, a
 * Contour or a drilling and not a Pocket's on the part's outline, 0 up to under the stock's thickness, `thickness` mm.
 */
export function startsProblem(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined, thickness: number): string | null {
  const type = step.task.type;
  for (const [id, start] of Object.entries(startsOf(step))) {
    if (type !== "pocket" && type !== "contour" && type !== "drill" && type !== "thread") return "A chamfer shapes each edge from its own top: it takes no starts typed.";
    const shape = Number(id);
    if (!isShapeKey(id)) return notAShapeKey(id);
    if (!step.regionIds.includes(shape)) return `Shape ${id} is not among the step's shapes: name it in shapeIds too.`;
    const feature = design?.regions.find((r) => r.id === shape)?.feature;
    if (!feature) return `Shape ${id} is not a part's shape: a start is typed for a part's shape only.`;
    if (!takesDepth(type, feature)) return `Shape ${id} is the part's outline: type the start of each of its levels, in levelCuts.`;
    if (typeof start !== "number" || !startAllowed(start, thickness)) return `The start typed for shape ${id} must be a number from 0 to under ${fmt(thickness)} mm, the stock's thickness.`;
  }
  return null;
}

/**
 * The step without the starts and ends typed for levels the outline no longer has, as a part's new STEP file leaves them: the keys
 * of `except` (outline id to the keys an agent has just named) are left, to be refused if the outline has none like them. An outline
 * whose levels are not known by key is left as it is. The step itself where nothing goes.
 */
export function withStaleLevelCutsDropped(step: Step, design: Design | null | undefined, except: Readonly<Record<string, readonly string[]>> = {}): Step {
  const tie = tieOf(step);
  if (!tie?.levelCuts) return step;
  const kept: Record<string, Record<string, LevelEnds>> = {};
  let dropped = false;
  for (const [id, levels] of Object.entries(tie.levelCuts)) {
    const feature = design?.regions.find((r) => String(r.id) === id)?.feature;
    const keys = feature?.kind === "outline" && !feature.lost ? (feature.areas ?? []).map((a) => a.key).filter(Boolean) : null;
    const left = Object.entries(levels).filter(([key]) => !keys || keys.length === 0 || keys.includes(key) || except[id]?.includes(key));
    if (left.length !== Object.keys(levels).length) dropped = true;
    if (left.length > 0) kept[id] = Object.fromEntries(left);
  }
  if (!dropped) return step;
  const { levelCuts: _was, ...rest } = tie;
  return withTie(step, Object.keys(kept).length > 0 ? { ...rest, levelCuts: kept } : rest);
}

/**
 * Why the starts and ends a step has typed for levels cannot be, in a sentence, or null: each for a part's outline among the step's
 * shapes in a Pocket, by a key the outline has, with a start (0 up to under the stock's thickness) or an end (more than 0 and at most
 * 2 mm past the bottom) or both, in stock `thickness` mm thick.
 */
export function levelCutsProblem(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined, thickness: number): string | null {
  for (const [id, levels] of Object.entries(levelCutsOf(step))) {
    if (step.task.type !== "pocket") return "levelCuts are for a pocket on a part's outline: a level is cleared by a pocket only.";
    if (!isShapeKey(id)) return notAShapeKey(id);
    const shape = Number(id);
    const feature = design?.regions.find((r) => r.id === shape)?.feature;
    if (!step.regionIds.includes(shape)) return `Shape ${id} is not among the step's shapes: name it in shapeIds too.`;
    if (feature?.kind !== "outline" || feature.lost) return `Shape ${id} is not a part's outline: levels are typed on a part's outline only; give a shape's own start and depth in starts and depths.`;
    const keys = (feature.areas ?? []).map((area) => area.key).filter(Boolean);
    for (const [key, ends] of Object.entries(levels)) {
      if (!keys.includes(key)) return `Shape ${id} has no level "${key}". Its levels: ${keys.map((k) => `"${k}"`).join(", ")}.`;
      if (ends.start === undefined && ends.depth === undefined) return `The level "${key}" of shape ${id} has neither a start nor a depth typed: give one, or null to take it away.`;
      if (ends.start !== undefined && (typeof ends.start !== "number" || !startAllowed(ends.start, thickness)))
        return `The start typed for level "${key}" of shape ${id} must be a number from 0 to under ${fmt(thickness)} mm, the stock's thickness.`;
      if (ends.depth !== undefined && (typeof ends.depth !== "number" || !allowed(ends.depth, thickness)))
        return `The depth typed for level "${key}" of shape ${id} must be a number more than 0 and at most ${fmt(deepestTyped(thickness))} mm, ${fmt(MOST_PAST)} mm past the stock's bottom.`;
    }
  }
  return null;
}
