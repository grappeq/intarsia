// The levels of a part: the flat heights its outline keeps, each to be
// picked by itself for a Pocket on the outline. What is picked, in the
// selection or in a step, is shapes and, by outline, the keys of its levels
// (`FromModel.levels`): an outline without an entry is the whole part, all
// its levels. Free of the window and the core, so that it can be tested.

import type { Design, DesignRegion, FlatArea, FoundShape, PlacedModel, Project, Ring, Step } from "../core/types";
import { fmt } from "../state/model";
import { pairWords } from "./built";
import { movedFound, sameStanding } from "./features";
import { stanceOf } from "./stance";
import { depthsHeld } from "./depths";
import { widthsHeld } from "./widths";
import { chooseShape, tieOf, withTie, type Chosen } from "./tie";

/** One level of a part: its outline's shape id, and the key of the area the outline keeps for it. */
export interface Level {
  shape: number;
  key: string;
}

/** By outline's shape id, the keys of its levels picked: as `FromModel.levels`. An outline without an entry is picked whole. */
export type Levels = Record<string, string[]>;

/** What is picked: shapes, and of the outlines among them, the levels when not all. */
export interface Picked {
  ids: readonly number[];
  levels: Levels;
}

/**
 * How a click takes a level or a part: `only` makes it all that is picked, `add` puts it in, `take` takes it out, `toggle` takes it
 * out when it is in and puts it in when it is not.
 */
export type How = "only" | "add" | "take" | "toggle";

/** What is pointed at, for the drawing and the 3D view to mark: a shape whole, or one level of an outline. */
export interface Target {
  shape: number;
  key?: string;
  /** Other shapes pointed at together with `shape`, whole, as at the button that adds the shapes alike to a picked one; `shape` is then the first of all. Missing for one shape or level. */
  also?: number[];
  /** Other levels of outlines pointed at together with the level `shape` and `key` name, as at a row of several levels. */
  alsoLevels?: { shape: number; key: string }[];
}

/** The shapes a target points at, whole: its own and those it names beside. A level of a shape points at none whole. */
export function targetShapes(target: Target | null | undefined): number[] {
  if (!target) return [];
  return target.key !== undefined ? [] : [target.shape, ...(target.also ?? [])];
}

/** Whether a level is among those pointed at: the level the target names, or one of those beside it. */
export const pointedLevel = (target: Target | null | undefined, shape: number, key: string): boolean =>
  !!target && ((target.shape === shape && target.key === key) || (target.alsoLevels ?? []).some((l) => l.shape === shape && l.key === key));

/** Whether a shape is among those pointed at, whole: where a level or a row of a level is pointed at, none is. */
export const pointedWhole = (target: Target | null | undefined, shape: number): boolean => targetShapes(target).includes(shape);

/** Whether two targets point at the same: the same shape or level, and the same shapes beside it. */
export function sameTargets(a: Target | null | undefined, b: Target | null | undefined): boolean {
  if (!a || !b) return !a && !b;
  const [x, y] = [a.also ?? [], b.also ?? []];
  const [p, q] = [a.alsoLevels ?? [], b.alsoLevels ?? []];
  return a.shape === b.shape && a.key === b.key && x.length === y.length && x.every((id, n) => id === y[n]) && p.length === q.length && p.every((l, n) => l.shape === q[n].shape && l.key === q[n].key);
}

/** The target that points at all of these shapes at once: the first, with the others beside it. Null for none. */
export function targetOf(shapes: readonly number[]): Target | null {
  return shapes.length === 0 ? null : { shape: shapes[0], ...(shapes.length > 1 ? { also: shapes.slice(1) } : {}) };
}

/** The target that points at all of these members at once: shapes whole, or levels, the first with the others beside it. Null for none. */
export function targetOfMembers(members: readonly { shape: number; key?: string }[]): Target | null {
  const levels = members.filter((m): m is { shape: number; key: string } => m.key !== undefined);
  if (levels.length === 0) return targetOf(members.map((m) => m.shape));
  const [first, ...rest] = levels;
  return { shape: first.shape, key: first.key, ...(rest.length > 0 ? { alsoLevels: rest.map(({ shape, key }) => ({ shape, key })) } : {}) };
}

/**
 * The levels of a shape that can be picked one by one: the areas of a part's outline, the highest floor first. A level's area holds
 * the deeper levels inside it, so the deepest is drawn last, on top, and takes the clicks where it lies. None for any other shape, for a lost outline, for an outline of one level, which is the
 * whole part, and for an outline with an area that has no key yet, as one written before version 10 until its shapes are worked out
 * again: a level picked has to be named.
 */
export function levelsOf(region: Pick<DesignRegion, "feature"> | undefined): FlatArea[] {
  const feature = region?.feature;
  if (!feature || feature.kind !== "outline" || feature.lost || !feature.areas || feature.areas.length < 2) return [];
  if (feature.areas.some((area) => !area.key)) return [];
  return [...feature.areas].sort((a, b) => b.floor - a.floor);
}

/** The keys of the levels of a shape that can be picked: see `levelsOf`. */
export const keysOf = (region: Pick<DesignRegion, "feature"> | undefined): string[] => levelsOf(region).map((area) => area.key!);

/** True for a part's outline whose levels can be picked one by one. */
export const hasLevels = (region: Pick<DesignRegion, "feature"> | undefined): boolean => levelsOf(region).length > 0;

/** Whether a point lies inside a ring, by the crossings of a line from it. */
function inside(ring: Ring, [x, y]: readonly [number, number]): boolean {
  let within = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i];
    const [xj, yj] = ring[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) within = !within;
  }
  return within;
}

/**
 * The level of an outline that a point of the drawing, mm, falls on: of the areas that hold it, the one with the lowest floor, which
 * is the one seen from above there, as a level's area holds the deeper ones inside it, and is drawn on top. Undefined where none does.
 */
export function levelAt(region: Pick<DesignRegion, "feature"> | undefined, point: readonly [number, number]): FlatArea | undefined {
  const on = levelsOf(region).filter((area) => inside(area.outer, point) && !(area.holes ?? []).some((hole) => inside(hole, point)));
  return on[on.length - 1];
}

/** The keys of an outline's levels that are picked: none when it is not, its own entry, or all its levels when it is picked whole. */
export function pickedKeys(picked: Picked, shape: number, keys: readonly string[]): string[] {
  if (!picked.ids.includes(shape)) return [];
  return picked.levels[String(shape)] ?? [...keys];
}

/** True for a level that is picked: by itself, or with its part picked whole. */
export function isLevelPicked(picked: Picked, level: Level): boolean {
  if (!picked.ids.includes(level.shape)) return false;
  const entry = picked.levels[String(level.shape)];
  return entry === undefined || entry.includes(level.key);
}

/** True for an outline that is picked whole: with no entry of levels. */
export const isWhole = (picked: Picked, shape: number): boolean => picked.ids.includes(shape) && picked.levels[String(shape)] === undefined;

const sameSet = (a: readonly string[], b: readonly string[]) => a.length === b.length && a.every((key) => b.includes(key));

/**
 * What is picked with the levels of outline `shape` made `keys`: none takes the outline out, all of its levels `all` make it whole,
 * and any other its entry. An outline put in goes after what is picked.
 */
function withKeys(picked: Picked, shape: number, keys: readonly string[], all: readonly string[]): Picked {
  const name = String(shape);
  const { [name]: _was, ...levels } = picked.levels;
  if (keys.length === 0) return { ids: picked.ids.filter((id) => id !== shape), levels };
  const ids = picked.ids.includes(shape) ? picked.ids : [...picked.ids, shape];
  return { ids, levels: sameSet(keys, all) ? levels : { ...levels, [name]: [...keys] } };
}

/**
 * What is picked once a level of an outline whose levels are `all` is clicked, `how`: `only`, that level and nothing else; `add`
 * puts it in, which changes nothing where its part is picked whole; `take` takes it out, leaving the part's other levels picked;
 * `toggle` either. Every level picked one by one is the part whole; the last level taken out takes the outline out.
 */
export function pickedLevel(picked: Picked, all: readonly string[], level: Level, how: How): Picked {
  if (how === "only") return withKeys({ ids: [], levels: {} }, level.shape, [level.key], all);
  const now = pickedKeys(picked, level.shape, all);
  const isIn = now.includes(level.key);
  const take = how === "take" || (how === "toggle" && isIn);
  if (take) return isIn ? withKeys(picked, level.shape, now.filter((key) => key !== level.key), all) : picked;
  return isIn ? picked : withKeys(picked, level.shape, [...now, level.key], all);
}

/** What is picked once a part is clicked whole by its outline, `shape`, `how`: as a shape is, with the levels of a part picked in part made all of them. */
export function pickedWhole(picked: Picked, shape: number, how: How): Picked {
  const name = String(shape);
  const { [name]: _was, ...levels } = picked.levels;
  if (how === "only") return { ids: [shape], levels: {} };
  const take = how === "take" || (how === "toggle" && isWhole(picked, shape));
  if (take) return picked.ids.includes(shape) ? { ids: picked.ids.filter((id) => id !== shape), levels } : picked;
  if (isWhole(picked, shape)) return picked;
  return { ids: picked.ids.includes(shape) ? picked.ids : [...picked.ids, shape], levels };
}

/**
 * The levels of what is picked held to it: an entry for a shape that is not picked, that is empty, or with `whole`, that holds all
 * the levels of its outline, goes. The same object where nothing changes.
 */
export function levelsHeld(levels: Levels, ids: readonly number[], design: Design | null | undefined, whole = true): Levels {
  if (Object.keys(levels).length === 0) return levels;
  const regions = new Map((design?.regions ?? []).map((region) => [region.id, region]));
  const kept = Object.entries(levels).filter(([id, keys]) => {
    if (!ids.includes(Number(id)) || keys.length === 0) return false;
    if (!whole) return true;
    const all = keysOf(regions.get(Number(id)));
    return all.length === 0 || !sameSet(keys, all);
  });
  return kept.length === Object.keys(levels).length ? levels : Object.fromEntries(kept);
}

/** The step with these levels picked, held to the shapes it has: as the file has them, with no `levels` where there are none. Only a tied step has levels. */
export function withLevels(step: Step, levels: Levels): Step {
  const tie = tieOf(step);
  if (!tie) return step;
  const kept = Object.fromEntries(Object.entries(levels).filter(([id, keys]) => step.regionIds.includes(Number(id)) && keys.length > 0));
  const { levels: _was, ...rest } = tie;
  if (Object.keys(kept).length === 0) return tie.levels === undefined ? step : withTie(step, rest);
  return withTie(step, { ...rest, levels: kept });
}

/** What a step has picked: its shapes, and the levels of its outlines. */
export const stepPicked = (step: Step): Picked => ({ ids: step.regionIds, levels: tieOf(step)?.levels ?? {} });

/** What is said when a level is clicked with a step open that takes a part whole. */
export const LEVELS_FOR_POCKETS = "Only a pocket takes a level. Double-click for the whole part.";

/**
 * A click on a level while `step` is open, `how`: the step with it put in or taken out, or why not, in a line. Only a Pocket takes
 * levels; the outline goes in as `chooseShape` puts it, which ties the pocket, or refuses. A level that is lost from its part can
 * still be taken out.
 */
export function chooseLevel(step: Step, design: Design, level: Level, how: How): Chosen {
  const all = keysOf(design.regions.find((region) => region.id === level.shape));
  const taking = how === "take" || (how === "toggle" && isLevelPicked(stepPicked(step), level));
  if (!taking && !all.includes(level.key)) return { step };
  if (step.task.type !== "pocket") return { refused: LEVELS_FOR_POCKETS };
  const picked = pickedLevel(stepPicked(step), all, level, how === "only" ? "toggle" : how);
  let next = step;
  if (!step.regionIds.includes(level.shape) && picked.ids.includes(level.shape)) {
    const chosen = chooseShape(step, design, level.shape);
    if ("refused" in chosen) return chosen;
    next = chosen.step;
    if (!tieOf(next)) return { refused: "This pocket is cut to its own numbers, and a level to the part's: tie it to the part first." };
  }
  return { step: withLevels({ ...next, regionIds: [...picked.ids] }, picked.levels) };
}

/** A click on a part whole, by its outline, while `step` is open, `how`: as a click on the outline, with the levels of a part picked in part made all of them. */
export function chooseWhole(step: Step, design: Design, shape: number, how: How): Chosen {
  const picked = stepPicked(step);
  const next = pickedWhole(picked, shape, how === "only" ? "add" : how);
  if (next === picked) return { step };
  const has = step.regionIds.includes(shape);
  if (has !== next.ids.includes(shape)) {
    const chosen = chooseShape(step, design, shape);
    if ("refused" in chosen) return chosen;
    return { step: withLevels(chosen.step, next.levels) };
  }
  return { step: withLevels(step, next.levels) };
}

/**
 * The project with each step's levels held to the shapes it has and the drawing has: wherever a shape leaves a step. The project
 * itself where nothing changes. A step's levels that came to be all of its outline's, as when a level it did not pick went with a
 * new file, stay as picked: the part is not taken whole for it.
 */
export function withLevelsPruned(project: Project): Project {
  let changed = false;
  const steps = project.steps.map((step) => {
    const levels = tieOf(step)?.levels;
    if (!levels) return step;
    const there = step.regionIds.filter((id) => project.design?.regions.some((region) => region.id === id));
    const kept = levelsHeld(levels, there, project.design, false);
    if (kept === levels) return step;
    changed = true;
    return withLevels(step, kept);
  });
  return changed ? { ...project, steps } : project;
}

/**
 * The steps with the levels they pick carried to a part's new file: by outline's id, each old key to the new keys of its level,
 * `keys`: one, or every piece where the level is now split by height. A key not named stays as it is; two that come to one are one.
 */
export function stepsWithLevelsCarried(steps: Step[], keys: ReadonlyMap<number, ReadonlyMap<string, readonly string[]>>): Step[] {
  if (keys.size === 0) return steps;
  // What is typed or recorded goes on under every new key; where two old keys come to one level, the number is kept only if both agree, else none.
  const carriedKeys = <T>(by: ReadonlyMap<string, readonly string[]> | undefined, typed: Record<string, T>): Record<string, T> => {
    if (!by) return typed;
    const out: Record<string, T> = {};
    const clash = new Set<string>();
    for (const [key, value] of Object.entries(typed)) {
      for (const to of by.get(key) ?? [key]) {
        if (Object.hasOwn(out, to) && JSON.stringify(out[to]) !== JSON.stringify(value)) clash.add(to);
        else out[to] = value;
      }
    }
    for (const to of clash) delete out[to];
    return out;
  };
  return steps.map((step) => {
    const tie = tieOf(step);
    const named = [tie?.levels, tie?.levelCuts, tie?.builtLevels];
    if (!tie || !named.some((by) => by && Object.keys(by).some((id) => keys.has(Number(id))))) return step;
    // Each level picked, typed for or recorded, goes on under its new key; two that come to one are one.
    const carried = Object.fromEntries(Object.entries(tie.levels ?? {}).map(([id, picked]) => {
      const by = keys.get(Number(id));
      return [id, by ? [...new Set(picked.flatMap((key) => by.get(key) ?? [key]))] : picked];
    }));
    const next: typeof tie = { ...tie };
    const carriedAll = <T>(all: Record<string, Record<string, T>>): Record<string, Record<string, T>> =>
      Object.fromEntries(Object.entries(all).map(([id, typed]) => [id, carriedKeys(keys.get(Number(id)), typed)] as const).filter(([, typed]) => Object.keys(typed).length > 0));
    if (tie.levelCuts) {
      const levelCuts = carriedAll(tie.levelCuts);
      if (Object.keys(levelCuts).length > 0) next.levelCuts = levelCuts;
      else delete next.levelCuts;
    }
    if (tie.builtLevels) {
      const builtLevels = carriedAll(tie.builtLevels);
      if (Object.keys(builtLevels).length > 0) next.builtLevels = builtLevels;
      else delete next.builtLevels;
    }
    return withLevels(withTie(step, next), carried);
  });
}

const mm = (value: number) => fmt(Math.round(value * 100) / 100);

/** A level in a few words, by how deep its floor lies below the surface of stock `thickness` mm thick: "Level 6 mm down". */
export function levelWords(area: Pick<FlatArea, "floor">, thickness: number): string {
  if (area.floor <= 1e-6) return "Level right through";
  const depth = thickness - area.floor;
  return depth >= 0 ? `Level ${mm(depth)} mm down` : `Level ${mm(-depth)} mm above the stock`;
}

/** Where a level is cut from and to, as the card's rows say it: from its top, or the stock's surface, to its floor. */
export function levelSpan(area: Pick<FlatArea, "top" | "floor">, thickness: number): string {
  const from = Math.max(0, thickness - (area.top ?? thickness));
  return pairWords([from, Math.max(0, thickness - area.floor)], area.floor <= 1e-6);
}

/** What a level is called where it is pointed at in the drawing: its words, its part's outline, and whether it is picked. */
export function levelLabel(level: { area: FlatArea; shape: number; partName?: string; thickness: number; picked: boolean }): string {
  const open = level.area.open ? ", open to the side" : "";
  return `${levelWords(level.area, level.thickness)}${open}, of shape ${level.shape} on ${level.partName ?? "a part no longer there"}${level.picked ? ", selected" : ""}`;
}

/**
 * The step with shape `id` taken out, as a click on it in the drawing takes it out, and with what the step holds for that shape
 * alone gone too: the depth or width typed for it and the levels picked of it. Also a shape the drawing no longer has. A step that is tied
 * stays tied when its last shape goes. The step itself where it does not hold the shape.
 */
export function withShapeTakenOut(step: Step, design: Design | null | undefined, id: number): Step {
  if (!step.regionIds.includes(id)) return step;
  const chosen = design ? chooseShape(step, design, id) : null;
  const out = chosen && "step" in chosen && !chosen.step.regionIds.includes(id) ? chosen.step : { ...step, regionIds: step.regionIds.filter((r) => r !== id) };
  return widthsHeld(depthsHeld(withLevels(out, tieOf(out)?.levels ?? {})));
}

/** What a card's row does as it is pointed at or reached by the keyboard: its shape or level lit, and let go. */
export function pointingAt(point: (target: Target | null) => void, target: Target) {
  const at = () => point(target);
  const away = () => point(null);
  return { onMouseEnter: at, onMouseLeave: away, onFocus: at, onBlur: away };
}

/** What the row of a level picked that the part's file no longer has says, pointed at. */
export const LEVEL_LOST = "Not on the part as it now is: cut by nothing.";

/** The levels a card shows under an outline: each picked level with its area, or none for a key no area has, a level lost. */
export function levelRows(step: Step, design: Design | null | undefined, shape: number): { key: string; area?: FlatArea }[] {
  const keys = tieOf(step)?.levels?.[String(shape)];
  if (!keys) return [];
  const areas = design?.regions.find((region) => region.id === shape)?.feature?.areas ?? [];
  return keys.map((key) => ({ key, area: areas.find((area) => area.key === key) }));
}

/**
 * What is said of the levels a step picked that its part has no longer: as the core says it when the step is made
 * (`lost_levels_said`), of the first outline with any; null where none is lost. An outline lost whole is said of elsewhere.
 */
export function lostLevelsSaid(step: Step, design: Design | null | undefined): string | null {
  for (const [id, keys] of Object.entries(tieOf(step)?.levels ?? {})) {
    const feature = design?.regions.find((region) => region.id === Number(id))?.feature;
    if (!feature || feature.kind !== "outline" || feature.lost || !step.regionIds.includes(Number(id))) continue;
    const lost = [...new Set(keys)].filter((key) => !(feature.areas ?? []).some((area) => area.key === key));
    if (lost.length === 0) continue;
    const [count, them, others, verb] = lost.length === 1 ? ["1 of the levels picked on", "it", "another", "is"] : [`${lost.length} of the levels picked on`, "them", "others", "are"];
    return `${count} shape ${id}, the part's outline, ${verb} not on the part as it now is: take ${them} out, or choose ${others}.`;
  }
  return null;
}

/** True for a part whose outline has areas without keys: written before version 10, until its shapes are worked out again. */
export function lacksLevelKeys(design: Design | null | undefined, modelId: number): boolean {
  return (design?.regions ?? []).some((region) => region.feature?.model === modelId && region.feature.kind === "outline" && !region.feature.lost && (region.feature.areas ?? []).some((area) => !area.key));
}

const box = (ring: Ring): [number, number, number, number] => [
  Math.min(...ring.map((p) => p[0])),
  Math.min(...ring.map((p) => p[1])),
  Math.max(...ring.map((p) => p[0])),
  Math.max(...ring.map((p) => p[1])),
];

/** How near two areas' floors and boxes are to be the same area, mm. */
const SAME = 0.05;

/**
 * The project with the keys written onto the areas of a part's outline that lack them, from shapes the core found for the part
 * placed as `asked`: each area takes the key of the found area at the same height whose box is its own. Only keys are written:
 * nothing of a shape moves, and an area that matches none stays without one. Null when the part is gone or stands otherwise than
 * `asked`; the same project when nothing is written.
 */
export function withLevelKeys(project: Project, asked: PlacedModel, found: readonly FoundShape[]): Project | null {
  const design = project.design;
  const now = design?.models?.find((model) => model.id === asked.id);
  if (!design || !now || !sameStanding(now, asked)) return null;
  const outline = movedFound(found, asked, now).find((shape) => shape.feature.kind === "outline");
  const offered = (outline?.feature.areas ?? []).filter((area) => area.key);
  if (offered.length === 0) return project;
  let changed = false;
  const regions = design.regions.map((region) => {
    const feature = region.feature;
    if (feature?.model !== asked.id || feature.kind !== "outline" || feature.lost || !feature.areas?.some((area) => !area.key)) return region;
    const taken = new Set(feature.areas.map((area) => area.key).filter(Boolean));
    const areas = feature.areas.map((area) => {
      if (area.key) return area;
      const mine = box(area.outer);
      const match = offered.find((other) => {
        if (taken.has(other.key) || Math.abs(other.floor - area.floor) > SAME) return false;
        const theirs = box(other.outer);
        return theirs.every((v, i) => Math.abs(v - mine[i]) <= SAME);
      });
      if (!match) return area;
      taken.add(match.key);
      changed = true;
      return { key: match.key, ...area };
    });
    return { ...region, feature: { ...feature, areas } };
  });
  return changed ? { ...project, design: { ...design, regions } } : project;
}

/**
 * What writes the keys of the levels of parts kept before version 10, given `find`, the core's shapes of a part placed so: for each
 * part of a drawing whose outline lacks them, its shapes are found once for each file, body and side up, and `apply` is given a
 * change that writes the keys from them (`withLevelKeys`), again each time the drawing lacks them, as after an undo. A part whose
 * file cannot be had, or that the core fails on, is asked about again the next time, as when its file is brought: until then its
 * levels stay without keys, not to be picked.
 */
export function createLevelKeying(find: (model: PlacedModel) => Promise<FoundShape[]>) {
  const asked = new Map<string, Promise<{ model: PlacedModel; shapes: FoundShape[] } | null>>();
  return (design: Design | null | undefined, apply: (update: (project: Project) => Project) => void): Promise<void>[] =>
    (design?.models ?? [])
      .filter((model) => lacksLevelKeys(design, model.id))
      .map((model) => {
        const name = `${model.fingerprint}|${model.body ?? ""}|${stanceOf(model)}`;
        let found = asked.get(name);
        if (!found) {
          const asking: Promise<{ model: PlacedModel; shapes: FoundShape[] } | null> = find(model).then(
            (shapes) => ({ model, shapes }),
            () => {
              // Not kept: asked again the next time.
              if (asked.get(name) === asking) asked.delete(name);
              return null;
            },
          );
          found = asking;
          asked.set(name, found);
        }
        return found.then((got) => {
          if (got) apply((project) => withLevelKeys(project, { ...got.model, id: model.id }, got.shapes) ?? project);
        });
      });
}

/** The outline of the part whose shape `id` is, to take the part whole by: null for a drawn shape, or a part without an outline that is not lost. */
export function wholePartOf(design: Design, id: number): number | null {
  const model = design.regions.find((region) => region.id === id)?.feature?.model;
  if (model === undefined) return null;
  return design.regions.find((region) => region.feature?.model === model && region.feature.kind === "outline" && !region.feature.lost)?.id ?? null;
}
