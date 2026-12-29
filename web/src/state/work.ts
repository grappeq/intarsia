// The long work of the core, each kind done in one place: whoever asks for it,
// a button, a tab, a right click or an agent, it is one task, shown as one,
// and the same work asked for twice while it goes on is done once.

import { isCancelled } from "../core/calls";
import { core } from "../core/client";
import type { CoreProgress } from "../core/protocol";
import type { Built, Part, PocketPreview, Project, Step, StockTimeline } from "../core/types";
import { builtFrom, builtLevelsFrom, type BuiltLevelPairs, type BuiltPairs } from "../model/built";
import { sizeLying } from "../model/lie";
import { sizeOfStock } from "../model/lyingAt";
import { hasSlantTurn, sizeSaid } from "../model/slant";
import { shownFromList } from "../model/listShown";
import { isTied } from "../model/tie";
import { sidesKey } from "./turn";
import { bothLacking, withBuildParts } from "../model/buildParts";
import type { GivenMaps } from "../model/maps";
import { withMaps } from "../model/maps";
import { whyNotGiven } from "../components/givenOut";
import { partName, partsOf } from "./model";
import type { Output } from "./store";
import { tasks, type Actor, type Task, type TaskHandle } from "./tasks";

/** The key of the task that takes the stock through the list. */
export const STOCK = "stock";
/** The key of the task that makes the files the ticks of the export tab come to. */
export const FILES = "files";
/** The key of the task that makes one step's G-code from its menu. */
export const GCODE = "gcode";
/** The key of the task that makes a step's parts and fits them. */
export const generateKey = (stepId: string) => `generate:${stepId}`;

const text = (e: unknown) => (e instanceof Error ? e.message : String(e));

export { isCancelled };

/** The project whose stock was last called off, until its stock is asked for again. */
let calledOff: Project | null = null;

/**
 * Whether the taking of this project's stock through its list was called
 * off, and not asked for again since. Whoever shows the stock says so, and
 * does not start it again unasked, whichever of them had asked for it.
 */
export const stockCalledOff = (project: Project): boolean => calledOff === project;

let runs = 0;
/** A name for one run of some work, to call its calls to the core off by. */
const runTag = (kind: string) => `${kind} ${++runs}`;

type Change = Parameters<TaskHandle["update"]>[0];

/**
 * The words of a counted "paths" stage after `lead`: "Working out the paths: level 14 of 46", the level in hand being the one
 * after those done, and how far the levels are, 0 to 1. Null for a stage with no count, which is said as it was.
 */
export function pathsCounted(lead: string, p: CoreProgress): { stage: string; part: number } | null {
  if (p.stage !== "paths" || !(p.total > 0)) return null;
  const done = Math.max(0, Math.min(p.done, p.total));
  return { stage: `${lead}: level ${Math.min(done + 1, p.total)} of ${p.total}`, part: done / p.total };
}

/**
 * What the core's words say of the stock being taken through a list of
 * steps called `names`, as changes to its task. The task is counted in the
 * steps of the list from where the core says it goes on: the steps before
 * are kept from the last time. Only the cutting of the stock at a step moves
 * the bar: a plug cut on its own board, and a file cut ahead on a copy to
 * measure the stock for a later step, do not.
 */
export function stockProgress(names: string[]) {
  /** Whether the cutting that is going on is of the stock, at the step in hand. */
  let ofStock = false;
  let begun = false;
  /** What the paths are said to be of, as the last "build" said it: the step's own name stays in the line. */
  let paths = "Working out the paths";
  const name = (at: number) => names[at] ?? "?";
  return (p: CoreProgress): Change | null => {
    switch (p.stage) {
      case "list": {
        ofStock = false;
        // Where it goes on from says what was kept; at the end, all is done.
        const kept = begun ? {} : { kept: p.done };
        begun = true;
        return { done: p.done, total: p.total, part: null, ...kept, ...(p.done < p.total ? { stage: name(p.done) } : {}) };
      }
      case "plug":
        ofStock = false;
        paths = `The plug of "${name(p.done)}"`;
        return { stage: paths, part: null };
      case "build":
        ofStock = false;
        paths = `The paths of "${name(p.done)}"`;
        return { stage: paths, part: null };
      case "paths": {
        ofStock = false;
        const counted = pathsCounted(paths, p);
        return counted ?? null;
      }
      case "ahead":
        ofStock = false;
        paths = `Measuring the stock after "${name(p.done)}"`;
        return { stage: paths, part: null };
      case "step":
        ofStock = true;
        paths = "Working out the paths";
        return { done: p.done, total: p.total, stage: name(p.done), part: null };
      case "cut":
        return ofStock && p.total > 0 ? { part: p.done / p.total } : null;
      default:
        return null;
    }
  };
}

/**
 * What the core's words say of one file being made and its board cut with
 * it, as changes to the task of the part it is for. For a facing that starts
 * where the material stands on the stock, the stock is first taken through the
 * list: that is said as one thing, whatever files are made and cut in it.
 */
export function fileProgress() {
  let inList = false;
  return (p: CoreProgress): Change | null => {
    switch (p.stage) {
      case "list":
      case "plug":
      case "build":
      case "ahead":
      case "step":
        // The end of the list: what follows is the file itself.
        inList = !(p.stage === "list" && p.done >= p.total);
        return inList ? { stage: "Taking the stock through the list", part: null } : null;
      case "paths":
        return inList ? null : (pathsCounted("Working out the paths", p) ?? { stage: "Working out the paths", part: null });
      case "write":
        return inList ? null : { stage: "Writing the G-code", part: null };
      case "cut":
        return inList || p.total <= 0 ? null : { stage: "Cutting with it", part: p.done / p.total };
      case "fit":
        return inList ? null : { stage: "Holding the two together", part: null };
      // Of a part being brought in: no file is made with it.
      case "shapes":
        return null;
    }
  };
}

/**
 * What the core's words say of a step's file shown out of the list (`shownFromList`), as changes to the task of its part called
 * `label`: the taking of the stock through the steps called `names` is said as "Stock, step by step" says it, counted, with the
 * step in hand under the bar. Once the list is through, the part's own words come back.
 */
export function listedProgress(names: string[], label: string) {
  const list = stockProgress(names);
  let at = 0;
  return (p: CoreProgress): Change | null => {
    if (p.stage === "list" && p.done >= p.total) return { label, stage: null, part: null };
    const change = list(p);
    if (!change) return null;
    if (change.done !== undefined) at = change.done;
    const count = names.length;
    const cut = p.stage === "cut" ? (change.part ?? 0) : 0;
    return {
      label: count < 2 ? "Cutting the stock" : `Cutting the stock, step ${Math.min(at + 1, count)} of ${count}`,
      ...(change.stage !== undefined ? { stage: change.stage } : {}),
      part: count > 0 ? (at + cut) / count : null,
    };
  };
}

/** A step of the list as the stock is taken through it: kept from the last time, done now, the one in hand, or still to come. */
export interface StockRow {
  name: string;
  state: "kept" | "done" | "now" | "wait";
  /** Of the one in hand: how far its cutting is, in percent, when that is known. */
  percent: number | null;
}

/**
 * The steps called `names` as the task that takes the stock through them has
 * them. All still to come before it says where it is, and when the list it
 * counts is not this one: the project has changed since it started.
 */
export function stockRows(names: string[], task: Task | null): StockRow[] {
  const counted = task !== null && task.total === names.length;
  return names.map((name, at) => {
    const state = !counted || at > task.done ? "wait" : at === task.done ? "now" : at < task.kept ? "kept" : "done";
    return { name, state, percent: state === "now" && task && task.part !== null ? Math.round(task.part * 100) : null };
  });
}

/**
 * Makes a call of the core that builds files with the parts the build lacks in hand: the core is asked which parts of the
 * project it lacks, only those are read and handed, and a call that finds one lacking all the same (the worker was started
 * anew) is asked once more. A project with no pocket down to the part has none lacking, and nothing is read or handed.
 */
export function withParts<T>(project: Project, ask: (given: GivenMaps) => Promise<T>, stepId?: string): Promise<T> {
  return withBuildParts(project, (p) => core.call("buildPartsLacking", p, stepId), ask, partReader);
}

const partReader = async () => (await import("../model/live")).partOf;

/** One file for the picked entries of the list, with the parts it is built from handed to the core. */
export const exportStepsOf = (project: Project, ids: string[]): Promise<Built> => withParts(project, (given) => core.call("exportSteps", project, ids, given));

/**
 * `withParts` for a step's preview. One shown out of the list takes the whole list through, so the maps of the parts go with it,
 * as `stockOf` gives them: without them a cut into a part is not named.
 */
function withPreviewGiven<T>(project: Project, stepId: string, ask: (given: GivenMaps) => Promise<T>): Promise<T> {
  if (!shownFromList(project, stepId)) return withParts(project, ask, stepId);
  return withMaps(project, async () => bothLacking(await core.call("modelMapsLacking", project), await core.call("buildPartsLacking", project, stepId)), ask, partReader);
}

/** A step's part built and simulated, with the parts it is built from handed to the core. */
export const previewPartOf = (project: Project, stepId: string, part: Part): Promise<PocketPreview> => withPreviewGiven(project, stepId, (given) => core.call("previewPart", project, stepId, part, given));

/**
 * Takes the stock through the list of a project, which also makes its files.
 * Asked for again for the same project while it goes on, it is the same run,
 * and the task is whoever asked first's. It can be called off: everyone who
 * asked then gets a failure that `isCancelled` knows.
 */
export function stockOf(project: Project, by: Actor = "user"): Promise<StockTimeline> {
  return tasks.once(STOCK, project, () => {
    const tag = runTag(STOCK);
    calledOff = null;
    const cancel = () => {
      // Known before the task ends, so that what shows the stock then finds it.
      calledOff = project;
      core.cancel(tag);
    };
    return tasks.run({ key: STOCK, label: "Cutting the stock", stage: "One step after the other", unit: "step", heavy: true, view: "design", by, onCancel: cancel }, (task) => {
      const said = stockProgress(project.steps.map((s) => s.name));
      const progress = (p: CoreProgress) => {
        const change = said(p);
        if (change) task.update(change);
      };
      // The maps of the parts are given first: only the parts whose maps the core lacks are read and sent.
      // The parts its files are built from go with them, in the same handing.
      return withMaps(
        project,
        async () => bothLacking(await core.call("modelMapsLacking", project), await core.call("buildPartsLacking", project)),
        (given) => core.work(tag, progress, "stockTimeline", project, given),
        async () => (await import("../model/live")).partOf,
      );
    });
  });
}

/**
 * Makes a step's parts and simulates them, and for a V-carve inlay fits the
 * plug into the pocket. `publish` is given what there is after each of them.
 * What could not be made is said in what comes back, not thrown. It can be
 * called off: it then fails with what `isCancelled` knows, whatever of it
 * was made. `again`: there is a result already, which stays meanwhile.
 */
export function makeOutput(project: Project, step: Step, publish?: (out: Output) => void, by: Actor = "user", again = false): Promise<Output> {
  const out: Output = { stepId: step.id, project, parts: {}, errors: [], fit: null, fitErrors: [] };
  const tell = () => publish?.({ ...out, parts: { ...out.parts }, errors: [...out.errors] });
  const parts = partsOf(step);
  const vcarve = step.task.type === "vcarve";
  const label = (i: number) => `Working out the ${partName(parts[i], step)}`;
  const tag = runTag("generate");
  return tasks.run({ key: generateKey(step.id), label: label(0), total: parts.length + (vcarve ? 1 : 0), heavy: true, view: "design", by, again, onCancel: () => core.cancel(tag) }, async (task) => {
    /** Follows one call to the core: each starts with nothing said of a list. */
    /** `listed`: the part's own label, where the call takes the stock through the list to show its file. */
    const watch = (listed?: string) => {
      const said = listed === undefined ? fileProgress() : listedProgress(project.steps.map((s) => s.name), listed);
      return (p: CoreProgress) => {
        const change = said(p);
        if (change) task.update(change);
      };
    };
    for (const [i, part] of parts.entries()) {
      task.update({ label: label(i), done: i, stage: null, part: null });
      try {
        const listed = part === "pocket" && shownFromList(project, step.id) ? label(i) : undefined;
        out.parts[part] = await withPreviewGiven(project, step.id, (given) => core.work(tag, watch(listed), "previewPart", project, step.id, part, given));
      } catch (e) {
        if (isCancelled(e)) throw e;
        for (const line of text(e).split("\n")) if (!out.errors.includes(line)) out.errors.push(line);
      }
      tell();
    }
    if (vcarve && out.parts.pocket && out.parts.plug) {
      task.update({ label: "Fitting the plug into the pocket", done: parts.length, stage: null, part: null });
      try {
        out.fit = await withParts(project, (given) => core.work(tag, watch(), "checkFit", project, step.id, given), step.id);
      } catch (e) {
        if (isCancelled(e)) throw e;
        out.fitErrors = text(e).split("\n");
      }
      tell();
    }
    return out;
  });
}

/**
 * Makes a step's files and shows them, for whoever asks: a button or an
 * agent. `current` gives the output that is shown, `show` shows one.
 *
 * Made for the first time, each part is shown as it comes. Made again, what
 * was made last stays shown until all of the new is there: nothing half
 * made takes its place. Called off, what was shown before is shown again,
 * unless something else has been shown since; it then fails with what
 * `isCancelled` knows.
 */
export async function remakeOutput(project: Project, step: Step, current: () => Output | null, show: (out: Output | null) => void, by: Actor = "user"): Promise<Output> {
  const before = current();
  const again = before !== null && before.stepId === step.id;
  try {
    const out = await makeOutput(project, step, again ? undefined : show, by, again);
    if (again) show(out);
    return out;
  } catch (e) {
    // Only parts of this run are taken back: not what another step showed meanwhile.
    if (isCancelled(e) && !again && current()?.stepId === step.id) show(before);
    throw e;
  }
}

/**
 * The files joined from some of the entries of the list, for the export tab:
 * one task for all that are being made, counted as they come. It starts with
 * the first file asked for and ends with the last one made.
 */
export function createFileRuns(join: (project: Project, ids: string[]) => Promise<Built>) {
  let task: TaskHandle | null = null;
  let asked = 0;
  let made = 0;
  return (project: Project, ids: string[]): Promise<Built> => {
    asked++;
    if (!task) task = tasks.start({ key: FILES, label: "Making the files", total: asked, unit: "file", heavy: true, view: "design" });
    else task.update({ total: asked });
    // A join that throws before it has begun is counted as one that failed.
    let run: Promise<Built>;
    try {
      run = join(project, ids);
    } catch (e) {
      run = Promise.reject(e);
    }
    return run.finally(() => {
      made++;
      if (made < asked) return task?.update({ done: made });
      task?.end();
      task = null;
      asked = made = 0;
    });
  };
}

/** The file that cuts some of the entries of the list, as one of the export tab's files. */
export const joinedFile = createFileRuns(exportStepsOf);

let begins = 0;
/**
 * A count of this page's, taken when the making of files that are to be recorded begins: a recording carries it, and one of files
 * begun earlier is not written over one of files begun later (`recordBuilt` in the store), whichever ends first.
 */
export const buildBegins = (): number => ++begins;

/** What `recordBuilt` gives the store. */
export type RecordAction = { type: "recordBuilt"; projectId: string; built: Record<string, BuiltPairs>; builtLevels?: Record<string, BuiltLevelPairs>; stock: number | Record<string, number>; begun: number };

/**
 * The stock's thickness at each step, as the material lies there: the core builds a step from the project as it lies at it, and
 * compares `builtStock` with that. The thickness of the first lie where the list has no quarter turn (the core is not asked then).
 */
export async function thicknessesLying(project: Project): Promise<(stepId: string) => number> {
  const first = project.base.thickness;
  if (sidesKey(project.steps) === "" || !project.design) return () => first;
  try {
    // Without the drawing, which the sides do not read: their `size` may carry no width and depth, so it is worked out here.
    // At a slant the core works the thickness out from the drawing, and the page does not.
    const slanted = hasSlantTurn(project);
    const sides = await core.call("stepSides", slanted ? project : { ...project, design: null });
    const stock: [number, number, number] = [...sizeOfStock(project.design, first)] as [number, number, number];
    return (id) => {
      const side = sides.find((s) => s.stepId === id);
      if (side?.face === null) return sizeSaid(side.size)?.[2] ?? first;
      const rotation = side?.rotation;
      return Array.isArray(rotation) && rotation.length === 3 ? sizeLying(rotation, stock)[2] : first;
    };
  } catch {
    return () => first;
  }
}

/**
 * Records what the tied steps among `stepIds` cut, as the files of `project` whose making began at `begun` (`buildBegins`) cut
 * them, in the open project's steps, with the stock's thickness they were cut in: one `recordBuilt` action, given to `apply`. For
 * files asked for, by the user or an agent, and not for what a view works out for itself. The one place the page asks the core
 * what to record: its `stepCuts` for `project`, each cut's `recorded` pair (slice 3.8). A step the core refuses, fails on, or gives
 * no pair for is not recorded. Never fails: the files are made whatever comes of this.
 */
export async function recordBuilt(project: Project, stepIds: readonly string[], apply: (action: RecordAction) => unknown, begun: number): Promise<void> {
  const built: Record<string, BuiltPairs> = {};
  const builtLevels: Record<string, BuiltLevelPairs> = {};
  const thickness = await thicknessesLying(project);
  const stock: Record<string, number> = {};
  for (const step of project.steps.filter((s) => stepIds.includes(s.id) && isTied(s))) {
    try {
      const answer = await core.call("stepCuts", project, step.id);
      if (answer && "cuts" in answer && answer.cuts.every((cut) => cut.recorded !== undefined)) {
        built[step.id] = builtFrom(step, answer.cuts);
        // The levels an outline was cleared as, level by level.
        builtLevels[step.id] = builtLevelsFrom(step, answer.cuts);
        stock[step.id] = thickness(step.id);
      }
    } catch {
      // Not recorded: the step says nothing of what changed until it is generated again.
    }
  }
  if (Object.keys(built).length > 0) await apply({ type: "recordBuilt", projectId: project.id, built, builtLevels, stock, begun });
}

/** The steps an output made the files of: its step, where every part of it was made and given out, and nothing was refused. */
export function builtByOutput(out: Output): string[] {
  const step = out.project.steps.find((s) => s.id === out.stepId);
  return step && out.errors.length === 0 && partsOf(step).every((part) => {
    const preview = out.parts[part];
    return preview !== undefined && !(preview.built && whyNotGiven(preview.built) !== null);
  }) ? [step.id] : [];
}
