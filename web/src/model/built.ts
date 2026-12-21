// What a step tied to the model cut when it was last generated, and what it
// cuts otherwise now. Each time files are asked for, the project records, in
// the step, each shape's start and end as the core says them (`recorded`),
// with the stock's thickness then; the core then says of a cut that differs
// what it was (`was`, and `wasThrough`), and the build says so once among
// its notes. Free of the window and the core, so that it can be tested.

import type { Design, Project, ShapeCut, Step, StockTimeline, Task } from "../core/types";
import { fmt } from "../state/model";
import { canTie, tieOf } from "./tie";

const mm = (value: number) => fmt(Math.round(value * 100) / 100);
const r3 = (value: number) => Math.round(value * 1000) / 1000;

/** By shape id: where its cut started and ended, mm below the surface, the stock's thickness for a cut right through. */
export type BuiltPairs = Record<string, [number, number]>;

/** The pairs the core gives for a generated step, for its present shapes only: an id given again after a shape is deleted would otherwise be spoken for. */
export function builtFrom(step: Pick<Step, "regionIds">, cuts: readonly ShapeCut[]): BuiltPairs {
  const out: BuiltPairs = {};
  for (const cut of cuts) {
    if (!step.regionIds.includes(cut.shape) || !Array.isArray(cut.recorded)) continue;
    out[String(cut.shape)] = [cut.recorded[0], cut.recorded[1]];
  }
  return out;
}

/** By outline's shape id, by level key: where the level's cut started and ended, as `BuiltPairs` has it of a shape. */
export type BuiltLevelPairs = Record<string, Record<string, [number, number]>>;

/** The pairs the core gives for each level a generated pocket cleared, by outline and key, for the step's present outlines only. */
export function builtLevelsFrom(step: Pick<Step, "regionIds">, cuts: readonly ShapeCut[]): BuiltLevelPairs {
  const out: BuiltLevelPairs = {};
  for (const cut of cuts) {
    if (!step.regionIds.includes(cut.shape)) continue;
    for (const level of cut.levels ?? []) {
      if (!Array.isArray(level.recorded)) continue;
      (out[String(cut.shape)] ??= {})[level.key] = [level.recorded[0], level.recorded[1]];
    }
  }
  return out;
}

const sameLevelPairs = (a: BuiltLevelPairs | undefined, b: BuiltLevelPairs): boolean => {
  const [x, y] = [Object.entries(a ?? {}), Object.entries(b)];
  return x.length === y.length && x.every(([id, keys]) => samePairs(keys, b[id] ?? {}));
};

const samePairs = (a: BuiltPairs | undefined, b: BuiltPairs): boolean => {
  const [x, y] = [Object.entries(a ?? {}), Object.entries(b)];
  return x.length === y.length && x.every(([id, pair]) => b[id] !== undefined && b[id][0] === pair[0] && b[id][1] === pair[1]);
};

/** Of a step's record, the shapes it still holds that are in the drawing: an id given again after a shape is deleted would otherwise be spoken for. */
const keptOf = (pairs: BuiltPairs, step: Pick<Step, "regionIds">, design: Design | null) =>
  Object.fromEntries(Object.entries(pairs).filter(([id]) => step.regionIds.includes(Number(id)) && (!design || design.regions.some((r) => r.id === Number(id)))));

/** Of a step's record of its levels, the outlines it still holds that are in the drawing. */
const keptLevelsOf = (pairs: BuiltLevelPairs, step: Pick<Step, "regionIds">, design: Design | null): BuiltLevelPairs =>
  Object.fromEntries(Object.entries(pairs).filter(([id]) => step.regionIds.includes(Number(id)) && (!design || design.regions.some((r) => r.id === Number(id)))));

/**
 * The project with `built` written into its tied steps, by step id, each for the step's present shapes only, with `stock`, the
 * thickness of the stock they were cut in (a number for all, or by step id where the material lies in another way at each). The project itself where nothing changes: a step not there, not tied, or holding these
 * pairs, of this stock, already.
 */
export function withBuilt(project: Project, built: Readonly<Record<string, BuiltPairs>>, stock: number | Readonly<Record<string, number>>, builtLevels: Readonly<Record<string, BuiltLevelPairs>> = {}): Project {
  const stockOf = (id: string) => (typeof stock === "number" ? stock : stock[id]);
  let changed = false;
  const steps = project.steps.map((step) => {
    const pairs = built[step.id];
    const tie = tieOf(step);
    if (!pairs || !tie || !canTie(step.task)) return step;
    const kept: BuiltPairs = keptOf(pairs, step, project.design);
    const levels: BuiltLevelPairs = keptLevelsOf(builtLevels[step.id] ?? {}, step, project.design);
    if (samePairs(tie.built, kept) && sameLevelPairs(tie.builtLevels, levels) && tie.builtStock === stockOf(step.id)) return step;
    changed = true;
    const { builtLevels: _was, ...rest } = tie;
    return { ...step, task: { ...step.task, fromModel: { ...rest, built: kept, ...(Object.keys(levels).length > 0 ? { builtLevels: levels } : {}), builtStock: stockOf(step.id) } } } as Step;
  });
  return changed ? { ...project, steps } : project;
}

/**
 * The project with each tied step's record, of its shapes and of its outlines' levels, held to the shapes the step holds and the
 * drawing has: for wherever a shape leaves a step or the drawing. The project itself where nothing changes.
 */
export function withBuiltPruned(project: Project): Project {
  let changed = false;
  const steps = project.steps.map((step) => {
    const tie = tieOf(step);
    if ((!tie?.built && !tie?.builtLevels) || !canTie(step.task)) return step;
    const kept = keptOf(tie.built ?? {}, step, project.design);
    const levels = keptLevelsOf(tie.builtLevels ?? {}, step, project.design);
    const same = Object.keys(kept).length === Object.keys(tie.built ?? {}).length && Object.keys(levels).length === Object.keys(tie.builtLevels ?? {}).length;
    if (same) return step;
    changed = true;
    const { built: _a, builtLevels: _b, ...rest } = tie;
    return { ...step, task: { ...step.task, fromModel: { ...rest, ...(tie.built ? { built: kept } : {}), ...(Object.keys(levels).length > 0 ? { builtLevels: levels } : {}) } } } as Step;
  });
  return changed ? { ...project, steps } : project;
}

/** Of two numbers that differ, the old as it reads differently from the new: to two decimals, or three where two read the same. */
function oldNumber(old: number, now: number): string {
  return mm(old) !== mm(now) ? mm(old) : fmt(r3(old));
}

/** Where a cut ends now, mm below the surface: as the core records it, else its depth. */
const endNow = (cut: ShapeCut): number => (Array.isArray(cut.recorded) ? cut.recorded[1] : (cut.depth ?? cut.start));

/** From where to where a pair cut, as the rows say it: "2 to 5 mm", "through", "2 mm to through". `through`: as the core says it went. */
export function pairWords(pair: readonly [number, number], through: boolean, start = mm(pair[0]), end = mm(pair[1])): string {
  if (through) return pair[0] > 0.0005 ? `${start} mm to through` : "through";
  return `${start} to ${end} mm`;
}

/**
 * What a row adds where its cut is not as when the step was last generated: "was 2 to 5", start and end, "was through", or
 * "was 2 mm to through", each number to as many decimals as it takes to read
 * otherwise than now; with the sentence for its title. For a chamfer, whose numbers are its edge's and not those of its row,
 * "changed", the numbers in the title alone. Nothing for a cut as it was, nor for one that went through and goes through from
 * where it started, whatever the stock's thickness then and now: unless a depth typed has it end elsewhere past the bottom, now or
 * then, which says what it went to then, "was 12.5", or "was through" as the part has it.
 */
export function wasWords(cut: ShapeCut, type?: Task["type"]): { text: string; title: string } | null {
  if (!Array.isArray(cut.was)) return null;
  const [start, end] = cut.was;
  const through = cut.wasThrough === true;
  // Right through then to a depth typed past the bottom: said by its number.
  const past = through && cut.wasPast !== undefined;
  const sameStart = Math.abs(start - cut.start) <= 0.001 && !cut.nothingToCut;
  if (sameStart && through && cut.through && !past && !cut.part) return null;
  const then = past ? `${start > 0.0005 ? `${oldNumber(start, cut.start)} to ` : ""}${oldNumber(end, endNow(cut))} mm, right through` : pairWords(cut.was, through, oldNumber(start, cut.start), oldNumber(end, endNow(cut)));
  const title = `When the step was last generated, this shape was cut ${then}${through ? "" : " below the surface"}: generate it again for files that cut it as it is now.`;
  if (type === "chamfer") return { text: "changed", title };
  // One form for what it was: "was 2 to 13", the start too where it did not move; through, or past the bottom, as it says it.
  const text = through && !past ? (sameStart ? "was through" : `was ${then}`) : `was ${oldNumber(start, cut.start)} to ${oldNumber(end, endNow(cut))}`;
  return { text, title };
}

/** The cuts that read otherwise than when the step was last generated: see `wasWords`. */
export const changedCuts = (cuts: readonly ShapeCut[]): ShapeCut[] => cuts.filter((cut) => wasWords(cut) !== null);

/** The mark of a step's line where shapes of it cut otherwise than when it was last generated, with its sentence. */
export function changedMark(changed: number): { text: string; title: string } | null {
  if (changed === 0) return null;
  return {
    text: "changed",
    title: `${changed === 1 ? "1 shape cuts" : `${changed} shapes cut`} otherwise than when the step was last generated: generate it again for files that cut ${changed === 1 ? "it" : "them"} as ${changed === 1 ? "it is" : "they are"} now.`,
  };
}

/** The steps a taking of the stock through the list made files of: each with no error, a file of its own, and that file made. */
export function stepsBuiltIn(result: Pick<StockTimeline, "steps" | "files">): string[] {
  return result.steps.filter((s) => !s.byHand && !s.suppressed && s.errors.length === 0 && s.file !== null && result.files[s.file]?.built).map((s) => s.stepId);
}

/** Whether a step was generated tied to the model and has a record of what it cut: only such a step can have changed since. */
export const wasGenerated = (step: Pick<Step, "task">): boolean => Object.keys(tieOf(step)?.built ?? {}).length > 0 || Object.keys(tieOf(step)?.builtLevels ?? {}).length > 0;

/** The steps of a project the core is to be asked of whether they changed since they were last generated: those with a record. */
export const stepsToAsk = (project: Pick<Project, "steps">): string[] => project.steps.filter(wasGenerated).map((step) => step.id);

/** Whether two counts of changed shapes by step say the same, so that nothing is set where nothing changed. */
export function sameCounts(a: ReadonlyMap<string, number>, b: ReadonlyMap<string, number>): boolean {
  return a.size === b.size && [...a].every(([id, n]) => b.get(id) === n);
}

/**
 * For agents, the shapes of a tied step that cut otherwise than when it was last generated: each with what it was cut from and to
 * then, and what it is cut from and to now, null where it has nothing to cut now; "through" as the core says it, with `depth`
 * where it went or goes through to a depth typed, past the bottom.
 */
export function changedSinceBuilt(cuts: readonly ShapeCut[]) {
  return changedCuts(cuts).map((cut) => ({
    shape: cut.shape,
    was: { from: r3(cut.was![0]), to: cut.wasThrough ? ("through" as const) : r3(cut.was![1]), ...(cut.wasThrough && cut.wasPast !== undefined ? { depth: r3(cut.was![1]) } : {}) },
    now:
      cut.nothingToCut || cut.recorded === null
        ? null
        : { from: r3(cut.start), to: cut.through ? ("through" as const) : r3(endNow(cut)), ...(cut.through && cut.part ? { depth: r3(endNow(cut)) } : {}) },
  }));
}

/** The notes of a file that say what of its steps cut otherwise than when they were last generated: for where the files are taken. */
export const changedNotes = (notes: readonly string[]): string[] => notes.filter((note) => CHANGED_NOTE.test(note));

/** What the core's note of a step that cuts otherwise than when it was last generated says: its first words, or that the stock's thickness changed. */
export const CHANGED_NOTE = /Since it was last generated:|[Tt]he stock is [\d.]+ mm thick, was [\d.]+/;

/**
 * Whether a step's record of what it cut was written again since `made`, the project a taking of the stock was made from: generating
 * the step again does it. The notes that file carries of what changed since the last generating were worked out against the record
 * `made` had, and no longer say so.
 */
export function recordRenewed(made: Pick<Project, "steps">, now: Pick<Project, "steps">, stepId: string): boolean {
  const [was, is] = [made, now].map((p) => {
    const step = p.steps.find((s) => s.id === stepId);
    const tie = step && tieOf(step);
    return JSON.stringify([tie?.built ?? null, tie?.builtLevels ?? null, tie?.builtStock ?? null]);
  });
  return was !== is;
}
