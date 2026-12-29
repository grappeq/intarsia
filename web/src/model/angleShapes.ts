// A part's shapes seen with the bar on the 4th axis turned to a slant, kept in the drawing beside those of its faces (keys `a30:…`).
// They are found when a turn to a slant counts in a list with parts, or a step holds one, and written anew whenever what they hang
// on changes: the part's file, body, side up, place, turn or lift, the bar's size or shape. By whatever way it changes, undo and a
// project opened too: what was found is kept by a stamp of all of that, and the drawing is held to it each time it changes. A shape a
// step holds keeps its id only where the core's key and the outline say it is surely the same; else it stays, marked lost. Free of the
// window, the reader and the core, which it is given.

import type { Design, DesignRegion, Feature, FoundShape, PlacedModel, Project, Ring, Step } from "../core/types";
import { isSuppressed, normaliseDesign } from "../state/model";
import { isTurn } from "../state/turn";
import { allShapesOf, withLayer } from "./features";
import type { Found } from "./notes";
import { MissingModel } from "./parts";
import { angleOfKey } from "./shapeFaces";
import { coreAngle, isSlantAngle } from "./slant";
import { stanceOf } from "./stance";

/** The slant angles whose shapes are wanted: those a turn that counts takes a bar on the axis to, and those of the shapes steps hold. */
export function anglesAsked(project: Pick<Project, "design" | "steps" | "base">): number[] {
  if (project.base.held !== "axis") return [];
  const out: number[] = [];
  const add = (angle: number) => {
    if (!out.includes(angle)) out.push(angle);
  };
  for (const step of project.steps) {
    if (isTurn(step.task) && step.task.to !== undefined && isSlantAngle(step.task.to) && !isSuppressed(step, project.steps as Step[])) add(coreAngle(step.task.to));
  }
  const held = new Set(project.steps.flatMap((step) => step.regionIds));
  for (const region of project.design?.regions ?? []) {
    const angle = region.feature && held.has(region.id) ? angleOfKey(region.feature.key) : null;
    if (angle !== null) add(angle);
  }
  return out;
}

/** All that a part's shapes of an angle hang on: two projects with the same stamp have the same shapes. */
export function angleStamp(project: Pick<Project, "id" | "design" | "base">, model: PlacedModel, angle: number): string {
  const { design, base } = project;
  return JSON.stringify([
    project.id,
    angle,
    [model.id, model.fingerprint, model.body, stanceOf(model), model.at, model.turn ?? 0, model.lift ?? 0, model.size],
    [(design?.width ?? 0) * (design?.scale ?? 1), (design?.height ?? 0) * (design?.scale ?? 1), base.thickness, base.bar ?? "rectangular"],
  ]);
}

/**
 * The stamp without what moves no shape out of its place on the page, or moves it with its part: the part's place along the bar and
 * the bar's length. With the part's file missing, shapes found for another of these are not known to be right.
 */
const standsStamp = (project: Pick<Project, "id" | "design" | "base">, model: PlacedModel, angle: number): string =>
  angleStamp({ ...project, design: project.design && { ...project.design, width: 0 } }, { ...model, at: [0, model.at[1]] }, angle);

// Why the shapes of a stamp could not be found, in the core's words; and who is to be told when that changes.
const failures = new Map<string, string>();
const listeners = new Set<() => void>();
let version = 0;
const told = () => {
  version++;
  listeners.forEach((listener) => listener());
};

/** For `useSyncExternalStore`: a failure to find shapes changes no project. */
export const angleNews = {
  subscribe: (listener: () => void) => (listeners.add(listener), () => void listeners.delete(listener)),
  version: () => version,
};

/** Why a part has no shapes of `angle` as it now stands, or null where none failed. */
export function angleWhy(project: Pick<Project, "id" | "design" | "base">, modelId: number, angle: number): string | null {
  const model = project.design?.models?.find((one) => one.id === modelId);
  return model ? (failures.get(angleStamp(project, model, coreAngle(angle))) ?? null) : null;
}

/** How near two lengths of a shape are to be one, mm: the key says a place to a hundredth, and a ring is thinned by less. */
const NEAR = 0.05;
const near = (a: number | undefined, b: number | undefined) => (a === undefined || b === undefined ? a === b : Math.abs(a - b) <= NEAR);

/** A ring's width, height and area: what a move does not change. */
function measured(ring: Ring): [number, number, number] {
  const xs = ring.map((p) => p[0]);
  const ys = ring.map((p) => p[1]);
  const twice = ring.reduce((sum, [x, y], i) => sum + x * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * y, 0);
  return [Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys), Math.abs(twice) / 2];
}

const sameRing = (a: Ring, b: Ring) => {
  const [p, q] = [measured(a), measured(b)];
  return near(p[0], q[0]) && near(p[1], q[1]) && Math.abs(p[2] - q[2]) <= Math.max(NEAR, p[2] * 0.005);
};

/**
 * Whether a found shape is surely the one kept under the same key: the same outline and holes by their measures, the same depth from
 * its top to its floor, and the same numbers of a hole, an edge and its levels. A key says a place in the part and no size.
 */
export function surelySame(old: Pick<DesignRegion, "outer" | "holes" | "feature">, found: FoundShape): boolean {
  const [a, b] = [old.feature!, found.feature];
  const depth = (f: Feature) => (f.top === undefined ? undefined : f.top - f.floor);
  return (
    a.key === b.key &&
    a.kind === b.kind &&
    old.holes.length === found.holes.length &&
    sameRing(old.outer, found.outer) &&
    near(depth(a), depth(b)) &&
    near(a.hole?.diameter, b.hole?.diameter) &&
    a.hole?.end === b.hole?.end &&
    near(a.edge?.width, b.edge?.width) &&
    a.edge?.side === b.edge?.side &&
    (a.areas?.length ?? 0) === (b.areas?.length ?? 0) &&
    (a.areas ?? []).every((area, i) => near(area.floor - a.floor, b.areas![i].floor - b.floor))
  );
}

const ofAngle = (region: DesignRegion, angle: number) => !!region.feature && angleOfKey(region.feature.key) === angle;
const byId = (regions: readonly DesignRegion[]) => JSON.stringify([...regions].sort((a, b) => a.id - b.id));

/**
 * The drawing with a part's shapes of `angle` written from `found`, what the core found of it there. A shape keeps its id only where a
 * found one is surely it; one a step holds that is not found again stays where it was, marked lost, and one no step holds goes. The
 * same drawing where nothing changes. For a drawing that is not scaled or mirrored.
 */
export function withAngleWritten(design: Design, modelId: number, angle: number, found: readonly FoundShape[], steps: readonly Pick<Step, "regionIds">[]): Design {
  const mine = allShapesOf(design, modelId).filter((region) => ofAngle(region, angle));
  const fresh = found.filter((shape) => angleOfKey(shape.feature.key) === angle);
  if (mine.length === 0 && fresh.length === 0) return design;
  const { design: laid, layer } = withLayer(design, design.models!.find((one) => one.id === modelId)!);
  let next = laid.regions.reduce((most, region) => Math.max(most, region.id), -1) + 1;
  const taken = new Set<number>();
  const written: DesignRegion[] = fresh.map((shape) => {
    // The one in place before one marked lost.
    const old = [...mine.filter((r) => !r.feature!.lost), ...mine.filter((r) => r.feature!.lost)].find((r) => !taken.has(r.id) && surelySame(r, shape));
    const id = old?.id ?? next++;
    taken.add(id);
    const { lost: _lost, ...feature } = shape.feature;
    return { id, layer, outer: shape.outer, holes: shape.holes, feature: { ...feature, model: modelId } };
  });
  const used = new Set(steps.flatMap((step) => step.regionIds));
  const lost = mine
    .filter((region) => !taken.has(region.id) && used.has(region.id))
    .map((region): DesignRegion => (region.feature!.lost ? region : { ...region, feature: { ...region.feature!, lost: true } }));
  const now = [...written, ...lost];
  if (byId(now) === byId(mine)) return design;
  return { ...laid, regions: [...laid.regions.filter((region) => !(region.feature?.model === modelId && ofAngle(region, angle))), ...now] };
}

/** The drawing without the shapes of angles that are no longer wanted and that no step holds. */
function trimmed(project: Project, design: Design, asked: readonly number[]): Design {
  const used = new Set(project.steps.flatMap((step) => step.regionIds));
  const regions = design.regions.filter((region) => {
    const angle = region.feature ? angleOfKey(region.feature.key) : null;
    return angle === null || used.has(region.id) || asked.includes(angle);
  });
  return regions.length === design.regions.length ? design : { ...design, regions };
}

/** What the core found of a part, with its shapes of each angle in `asks` after the others; an angle that fails is said as a note. */
export async function withAnglesFound(top: Found, asks: readonly (readonly [number, () => Promise<Found>])[]): Promise<Found> {
  let found = top;
  for (const [angle, ask] of asks) {
    try {
      const there = await ask();
      found = { ...found, shapes: [...found.shapes, ...there.shapes.filter((shape) => angleOfKey(shape.feature.key) === angle)] };
    } catch (error) {
      const note = angleFailed(angle, error);
      found = { ...found, notes: [...found.notes, note], passing: [...(found.passing ?? []), note] };
    }
  }
  return found;
}

/** The words for an angle's shapes that could not be found. */
export const angleFailed = (angle: number, error: unknown): string =>
  `The part's shapes seen with the bar turned to ${angle}° could not be found: ${(error instanceof Error ? error.message : String(error)).replace(/\.$/, "")}.`;

/** How many stamps' finds are kept: enough for the undos of a sitting. */
const KEPT = 200;

/**
 * Keeps the open project's shapes of its slant angles: `look` is called with the project each time it changes, and with how to change
 * it, quietly, with no step to undo; it answers with the finds it began. A find that fails marks the held shapes lost and takes the
 * others away (`angleWhy` then says why). Where the part's file is not at hand, the drawing is left as it is while the part stands
 * in the bar as it did for the shapes it has, and the held ones are marked lost once it does not: they cannot be found anew.
 */
export function createAngleKeeper(find: (model: PlacedModel, project: Project, angle: number) => Promise<FoundShape[]>, failed?: (model: PlacedModel, message: string) => void) {
  // By stamp: what was found, or null for none that could be had.
  const finds = new Map<string, { found: FoundShape[] | null; away?: boolean } | Promise<void>>();
  // By project, part and angle: the shapes last known to be right, and what they were right for. From a find, or else the drawing as
  // first seen, as a project opened before its part's file is brought.
  const right = new Map<string, { stamp: string; stands: string; found: FoundShape[] }>();
  const rightKey = (project: Project, modelId: number, angle: number) => JSON.stringify([project.id, modelId, angle]);
  let latest: Project | null = null;

  const write = (stamp: string, modelId: number, angle: number, found: readonly FoundShape[]) => (now: Project): Project => {
    const model = now.design?.models?.find((one) => one.id === modelId);
    if (!now.design || !model || angleStamp(now, model, angle) !== stamp) return now;
    const design = withAngleWritten(normaliseDesign(now.design), modelId, angle, found, now.steps);
    return byId(design.regions) === byId(now.design.regions) ? now : { ...now, design };
  };

  /** The drawing held to what is known with the part's file missing. */
  const writeAway = (stamp: string, modelId: number, angle: number) => (now: Project): Project => {
    const model = now.design?.models?.find((one) => one.id === modelId);
    const had = right.get(rightKey(now, modelId, angle));
    if (!model || !had || angleStamp(now, model, angle) !== stamp) return now;
    if (standsStamp(now, model, angle) !== had.stands) return write(stamp, modelId, angle, [])(now);
    // Back as it was found for: what was found then, as after the bar is typed back.
    return stamp === had.stamp ? write(stamp, modelId, angle, had.found)(now) : now;
  };

  function look(project: Project, apply: (update: (project: Project) => Project) => void): Promise<void>[] {
    latest = project;
    const design = project.design;
    if (!design) return [];
    const asked = anglesAsked(project);
    if (trimmed(project, design, asked) !== design) {
      apply((now) => (now.design ? { ...now, design: trimmed(now, now.design, anglesAsked(now)) } : now));
    }
    return (design.models ?? []).flatMap((model) =>
      asked.flatMap((angle) => {
        const stamp = angleStamp(project, model, angle);
        const stands = standsStamp(project, model, angle);
        const key = rightKey(project, model.id, angle);
        if (!right.has(key)) {
          const drawn = allShapesOf(design!, model.id).filter((region) => ofAngle(region, angle) && !region.feature!.lost);
          if (drawn.length > 0) right.set(key, { stamp, stands, found: drawn.map((region) => ({ outer: region.outer, holes: region.holes, feature: region.feature! })) });
        }
        const had = finds.get(stamp);
        // Asked already: handed on, so that who must wait for the shapes can.
        if (had instanceof Promise) return [had];
        if (had?.away) {
          const update = writeAway(stamp, model.id, angle);
          if (update(project) !== project) apply(update);
          return [];
        }
        if (had) {
          // As after an undo: the drawing is held to what was found for this stamp.
          const update = write(stamp, model.id, angle, had.found ?? []);
          if ((had.found || failures.has(stamp)) && update(project) !== project) apply(update);
          return [];
        }
        for (const old of finds.keys()) {
          if (finds.size <= KEPT) break;
          finds.delete(old);
          failures.delete(old);
        }
        const settle = (found: FoundShape[] | null, away: boolean) => {
          finds.set(stamp, { found, away });
          if (found) right.set(key, { stamp, stands, found });
          if (latest) apply(away ? writeAway(stamp, model.id, angle) : write(stamp, model.id, angle, found ?? []));
          told();
        };
        const asking = find(model, project, angle).then(
            (found) => {
              failures.delete(stamp);
              settle(found, false);
            },
            (error: unknown) => {
              const message = angleFailed(angle, error);
              const away = error instanceof MissingModel;
              if (!away) failures.set(stamp, message);
              settle(null, away);
              failed?.(model, message);
            },
          );
        finds.set(stamp, asking);
        return [asking];
      }),
    );
  }

  /** Forgets what failed, so that it is asked again: for when a model's file has been brought. */
  return Object.assign(look, {
    again: () => {
      for (const [stamp, had] of finds) if (!(had instanceof Promise) && had.found === null) finds.delete(stamp);
      failures.clear();
      told();
    },
  });
}
