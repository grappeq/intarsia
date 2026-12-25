// A run of one step's files, logged: which files it is logged from (those on screen, or made again), and the tool list written
// with the run's entries. Shared by the agent's step_log_run and the page's "Log a run…", so that the two decide and write
// alike. Free of the window: it reaches the app through a Host, as an agent's command does.

import type { Host } from "../agent/host";
import type { CutResult, Step, Tool } from "../core/types";
import { listFindings, listHeading, listSays } from "./listSays";
import { missingFor, missingSettings, resolveTool } from "./model";
import { heldFor, type Waiting } from "../model/undersideWaits";
import { runFiles, runRefused, sameButLogs, sameEntry, withRun, type RunFile, type RunGroup, type RunSaid } from "./runLog";
import type { AppState, Output, Stage, Timeline } from "./store";
import { stepWhereNow } from "./stepWhere";
import { tasks } from "./tasks";
import { buildBegins, builtByOutput, generateKey, recordBuilt, remakeOutput } from "./work";

/**
 * The files on screen, when a run can be logged from them: they are the step's, of the project as it is but for the logs its
 * tools carry, and whole: not while they are being made, when the parts still to come are not there yet. Null when they must be
 * made again.
 */
export function shownFor(state: Pick<AppState, "output" | "project">, step: Step): Output | null {
  const shown = state.output;
  return shown && shown.stepId === step.id && sameButLogs(shown.project, state.project) && !tasks.find(generateKey(step.id)) ? shown : null;
}

/** What the step still lacks before its files can be made, as its panel says it; null when nothing. */
export function filesMissing(state: Pick<AppState, "tools" | "project" | "lists">, step: Step, waiting: Waiting | null = heldFor(state.project, step)): string | null {
  const every = [...state.tools, ...state.project.tools.filter((t) => !state.tools.some((own) => own.id === t.id))];
  return missingFor(step, state.project.design, (id) => resolveTool(id, state.tools, state.project), stepWhereNow(state.project, step.id).thickness, waiting) ?? missingSettings(step, every, state.lists, state.project);
}

/**
 * Makes a step's files and simulates them, as the step's own Generate does, and shows them: the step is opened first, what was
 * made last stays until the new is there, and what a tied step cuts is recorded. Check `filesMissing` first.
 */
export async function makeStepFiles(host: Host, step: Step, by: "user" | "agent"): Promise<Output> {
  const project = host.state().project;
  // The step is opened first, so that its panel shows the files being made.
  await host.apply({ type: "setActiveStep", id: step.id });
  // As from the step's own button: what was made last stays until the new is there, and comes back when this is called off.
  const begun = buildBegins();
  const out: Output = await remakeOutput(
    project,
    step,
    () => host.state().output,
    (output) => void host.apply({ type: "setOutput", output }),
    by,
  );
  await host.apply({ type: "setOutput", output: out });
  // Generated: what the step cuts is recorded, as the panel's Generate records it.
  await recordBuilt(out.project, builtByOutput(out), (action) => host.apply(action), begun);
  const stage: Stage = out.fit ? "fit" : out.parts.pocket ? "pocket" : out.parts.plug ? "plug" : "drawing";
  await host.apply({ type: "setStage", stage });
  return out;
}

/** The files a run of a step is logged from, each with the rows that ran in it, read against the tool list as it is now. */
export interface StepRun {
  out: Output;
  /** The step as its files were made. */
  step: Step;
  files: RunFile[];
}

/** A file the list says not to run (`listFindings`) is refused too, in the card's words. */
function byList(file: RunFile, timeline: Timeline | null, out: Output, stepId: string): RunFile {
  const preview = out.parts[file.part];
  if (file.refused !== null || !preview) return file;
  const found = listFindings(listSays(timeline, out.project, stepId, file.part), preview.problems);
  return found ? { ...file, refused: `${listHeading(file.file ?? file.name)}: ${found.map((line) => line.replace(/\.$/, "")).join("; ")}.` } : file;
}

/**
 * The step's files as on screen, or made by `make` when those are not of the project as it is, with the rows that ran in them.
 * A file with problems of its own, or that the stock, step by step, says not to run, is refused.
 */
export async function stepRun(host: Host, step: Step, make: () => Promise<Output>): Promise<StepRun> {
  // Taken before the files are made, which records what they cut and so points the list at a newer project than theirs.
  const listed = host.state().timeline;
  const out = shownFor(host.state(), step) ?? (await make());
  await host.freshTools?.();
  const built = out.project.steps.find((s) => s.id === step.id) ?? step;
  return { out, step: built, files: runFiles(built, out, host.state().tools).map((file) => byList(file, listed, out, step.id)) };
}

/**
 * Why a run of these files is not logged: those of them that are refused (`stepRun`). Parts that
 * could not be made for the same reasons are said together: the step's errors are not told apart by part.
 */
export function refusedSaid(files: RunFile[]): string {
  const said: { names: string[]; why: string }[] = [];
  for (const f of files) {
    if (f.refused === null) continue;
    const head = `The ${f.name} could not be made: `;
    const why = f.file === null && f.refused.startsWith(head) ? f.refused.slice(head.length) : null;
    const same = why === null ? undefined : said.find((s) => s.why === why && s.names.length > 0);
    if (same) same.names.push(f.name);
    else said.push(why === null ? { names: [], why: f.refused } : { names: [f.name], why });
  }
  return said.map((s) => (s.names.length > 0 ? `The ${s.names.join(" and ")} could not be made: ${s.why}` : s.why)).join(" ");
}

/** The tool list a save elsewhere kept without the run, or without some of its entries. */
export class RunNotKept extends Error {}

/** A run that cannot be written into the tool list as it is now (`runRefused`): nothing of it is written. */
export class RunRefused extends Error {}

/**
 * Writes the run's entries into the tool list as it is now, as the tool sheet's own log writes one, waits for the list to be
 * saved, and gives each entry with its place in its row's log. An entry the same as one its row had before (the same run logged
 * twice) is told by there being one more of them; where a save elsewhere kept the list without one, `RunNotKept`.
 */
export async function writeRun(host: Host, logged: RunGroup[], said: RunSaid): Promise<{ group: RunGroup; entry: CutResult; place: number }[]> {
  const now = host.state().tools;
  const refused = runRefused(now, logged, said);
  if (refused) throw new RunRefused(refused);
  const { tools, entries } = withRun(now, logged, said);
  // Each group has its entry, or nothing is written.
  if (entries.length !== logged.length) throw new RunRefused("A row of the run is no longer in the tool list.");
  await host.apply({ type: "setTools", tools });
  await host.toolsSaved?.();
  const kept = host.state().tools;
  const matches = (list: Tool[], e: (typeof entries)[number]) => {
    const [material, profile] = e.group.row.split("@");
    const row = list.find((t) => t.id === e.group.toolId)?.cutting.find((c) => c.material === material && (c.profile ?? undefined) === (profile || undefined));
    return (row?.log ?? []).map((x) => sameEntry(x, e.entry));
  };
  const count = (list: Tool[], e: (typeof entries)[number]) => matches(list, e).filter(Boolean).length;
  if (entries.some((e) => count(kept, e) <= count(now, e))) throw new RunNotKept("The tool list was changed somewhere else at the same moment, and the change made there was kept.");
  return entries.map((e) => ({ ...e, place: matches(kept, e).lastIndexOf(true) }));
}
