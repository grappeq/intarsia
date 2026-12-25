// A run of one step, logged with the cutting rows that cut it: which rows of the tool list ran in the step's files, for how
// long and at what numbers, and the tool list with an entry added to each of them. Free of the window, so that an agent's
// command and the page's menu both build on it.
//
// The rows are picked as the core picks them when it makes the files (`Context::tool` and `cut_piece_out` in build/context.rs and build/inlay_flat.rs): a tool
// of the step runs its row for what the file cuts, on the profile the step names for it, with the numbers the step changes;
// the end mill that cuts a plug out of its board runs its plain row as it is.

import { whyNotGiven } from "../components/givenOut";
import coreValues from "../core/core-values.json";
import type { CutOverride, CutResult, CutValues, CuttingSettings, Part, PocketPreview, Project, Step, Tool } from "../core/types";
import { cutOutDepth, cutRow, cutsPlugOut, displayName, fmt, partName, partsOf, sameToolsButLogs, stepMaterial, stepToolIds } from "./model";

/** The longest running time an entry holds, minutes: the core's limit. */
export const MOST_RUN_MINUTES: number = coreValues.log.minutes.max;
/** The least running time that is typed in, minutes: an entry keeps a tenth. A shorter simulated time is kept as a tenth. */
export const LEAST_RUN_MINUTES = 0.1;

/** What a run is logged from: a step's files as they were made (an `Output` of the store), each part with its file. */
export interface RunSource {
  stepId: string;
  /** The project as it was when the files were made. */
  project: Project;
  parts: Partial<Record<Part, Pick<PocketPreview, "built" | "problems">>>;
  /** Why a part could not be made. */
  errors: string[];
}

/** A row's key as the tool list and the commands name it: its material, or material@profile. */
export const rowKey = (row: { material: string; profile?: string | null }): string => (row.profile ? `${row.material}@${row.profile}` : row.material);

/** A row's numbers, as a log entry records them: without the keys it has not got. */
export function cutValues(row: CutValues): CutValues {
  // In the order the core writes them.
  return {
    rpm: row.rpm,
    feed: row.feed,
    plunge: row.plunge,
    stepover: row.stepover,
    ...(row.stepoverUnit !== undefined ? { stepoverUnit: row.stepoverUnit } : {}),
    stepdown: row.stepdown,
    ...(row.passes !== undefined ? { passes: row.passes } : {}),
  };
}

/** A row's numbers with a step's own in their place, as the core's `CutOverride::apply` makes them: a stepover the step gives is in mm. */
export function withChange(row: CutValues, change: CutOverride | undefined): CutValues {
  const out = cutValues(row);
  if (!change) return out;
  if (change.rpm !== undefined) out.rpm = change.rpm;
  if (change.feed !== undefined) out.feed = change.feed;
  if (change.plunge !== undefined) out.plunge = change.plunge;
  if (change.stepover !== undefined) {
    out.stepover = change.stepover;
    delete out.stepoverUnit;
  }
  if (change.stepdown !== undefined) out.stepdown = change.stepdown;
  return out;
}

const NUMBERS = ["rpm", "feed", "plunge", "stepover", "stepoverUnit", "stepdown", "passes"] as const;

/** Which of the numbers `at` differ from the row's. */
function differing(row: CutValues, at: CutValues): (keyof CutValues)[] {
  return NUMBERS.filter((key) => (key === "stepoverUnit" ? (row[key] ?? "mm") !== (at[key] ?? "mm") : row[key] !== at[key]));
}

/** One cutting row that ran in one file. */
export interface RunRow {
  part: Part;
  /** The file's name. */
  file: string;
  toolId: string;
  /** The tool's name as the tool list shows it, with its coating. */
  tool: string;
  /** material, or material@profile. */
  row: string;
  /** Simulated minutes in this file, summed where the tool is loaded more than once. Null where they are counted with another row of the same tool: an end mill that clears on a profile row, or with the step's numbers, and cuts the plug out on its plain row as it is. */
  minutes: number | null;
  /** The numbers it cut at: the row's, with the step's own in their place. */
  at: CutValues;
  /** The numbers the step changed from the row's, by name; empty when it cut at the row's own. */
  changed: (keyof CutValues)[];
  /** It cuts the plug out of its board. */
  cutOut: boolean;
  /** Why it cannot be logged; missing when it can. */
  why?: string;
  /** Why, in short: its tool is only in the project, the tool list's tool has no such row, or the project's has none. */
  cause?: "project only" | "no row" | "no project row";
}

/** One file of a step, with the rows that ran in it. */
export interface RunFile {
  part: Part;
  /** What the part is called, as step_build names it: pocket, plug, insert, or the operation. */
  name: string;
  /** The file's name; null when it was not made. */
  file: string | null;
  /** Why it is not a file to log a run of: it could not be made, its simulation found problems, or the list says not to run it (`stepRun`). Null when it is one. */
  refused: string | null;
  rows: RunRow[];
}

/** The end mill that cuts the plug out of its board in the plug's file, as the core chooses it: the one chosen for it, else the widest of the inlay's end mills long enough to go through. */
export function cutOutToolId(step: Step, project: Project): string | undefined {
  const task = step.task;
  if (!cutsPlugOut(task)) return undefined;
  if (step.cutOutToolId !== undefined) return step.cutOutToolId;
  if (task.type !== "vcarve" && task.type !== "flat") return undefined;
  const depth = cutOutDepth(step, project);
  return task.clearingToolIds
    .map((id) => project.tools.find((t) => t.id === id && t.kind === "flat_end"))
    .filter((t): t is Tool => t !== undefined)
    .sort((a, b) => b.diameter - a.diameter)
    .find((t) => t.fluteLength === undefined || t.fluteLength >= depth)?.id;
}

/** The first few problems the simulation found in a file, in a line. */
const problemsSaid = (file: string, problems: { line: number; message: string }[]) =>
  `The simulation found ${problems.length === 1 ? "a problem" : `${problems.length} problems`} in ${file}, and a file with problems is not one to run: ${problems
    .slice(0, 3)
    .map((p) => `line ${p.line}: ${p.message}`)
    .join("; ")}${problems.length > 3 ? "; …" : ""}`;

/**
 * The files of a step as they were made, each with the cutting rows that ran in it: per tool, the row of the tool list it ran
 * (`tools`), its simulated minutes and the numbers it cut at. A row that cannot be logged says why: its tool is only in the
 * project, or the tool list's tool has no such row. A part that was not made, or whose simulation found problems, is refused.
 */
export function runFiles(step: Step, made: RunSource, tools: Tool[]): RunFile[] {
  const project = made.project;
  // The tools of the step's own work: a tool chosen for the cut-out alone is not one.
  const work = stepToolIds({ ...step, cutOutToolId: undefined });
  const cutter = cutOutToolId(step, project);
  return partsOf(step).map((part): RunFile => {
    const name = partName(part, step);
    const preview = made.parts[part];
    if (!preview) {
      const why = made.errors.length > 0 ? made.errors.join(" ") : "It was not made.";
      return { part, name, file: null, refused: `The ${name} could not be made: ${why}`, rows: [] };
    }
    const file = preview.built.fileName;
    // A file whose text is not given out cannot have been run.
    const held = whyNotGiven(preview.built);
    if (held !== null) return { part, name, file, refused: held, rows: [] };
    const material = stepMaterial(step, project, part);
    // A tool's minutes in the file, summed where it comes more than once.
    const minutes = new Map<string, number>();
    for (const t of preview.built.stats.perTool) minutes.set(t.toolId, (minutes.get(t.toolId) ?? 0) + t.minutes);
    const rows: RunRow[] = [];
    for (const [toolId, simulated] of minutes) {
      const inProject = project.tools.find((t) => t.id === toolId);
      const own = tools.find((t) => t.id === toolId);
      const shownName = displayName((own ?? inProject)?.name ?? toolId, (own ?? inProject)?.coating);
      const row = (profile: string | undefined, change: CutOverride | undefined, cutOut: boolean, simulatedMinutes: number | null): RunRow => {
        const key = rowKey({ material, profile });
        const built = inProject ? cutRow(inProject, material, profile) : undefined;
        const base: CutValues = cutValues(built ?? { rpm: 0, feed: 0, plunge: 0, stepover: 0, stepdown: 0 });
        const at = withChange(base, change);
        const out: RunRow = { part, file, toolId, tool: shownName, row: key, minutes: simulatedMinutes, at, changed: differing(base, at), cutOut };
        if (!own) Object.assign(out, { why: `"${shownName}" is only in this project, not in the tool list: its log is not here.`, cause: "project only" });
        else if (!cutRow(own, material, profile)) Object.assign(out, { why: `"${shownName}" in the tool list has no ${key} row.`, cause: "no row" });
        else if (!built) Object.assign(out, { why: `"${shownName}" in the project has no ${key} row.`, cause: "no project row" });
        return out;
      };
      const isCutter = part === "plug" && toolId === cutter;
      const isWork = work.includes(toolId) || !isCutter;
      const stepRow = isWork ? row(step.rowProfiles?.[toolId], step.cutOverrides?.[toolId], false, simulated) : undefined;
      if (stepRow) rows.push(stepRow);
      if (isCutter) {
        const plain = row(undefined, undefined, true, stepRow ? null : simulated);
        // The same row at the same numbers is one row, which also cuts the plug out.
        if (stepRow && stepRow.row === plain.row && JSON.stringify(stepRow.at) === JSON.stringify(plain.at)) stepRow.cutOut = true;
        else rows.push(plain);
      }
    }
    const refused = preview.problems.length > 0 ? problemsSaid(file, preview.problems) : null;
    return { part, name, file, refused, rows };
  });
}

/** One row a run is logged with: the files it ran in, summed. */
export interface RunGroup {
  toolId: string;
  tool: string;
  row: string;
  parts: Part[];
  files: string[];
  /** Simulated minutes over its files; null where they are counted with another row (see `RunRow.minutes`). */
  minutes: number | null;
  at: CutValues;
  changed: (keyof CutValues)[];
  cutOut: boolean;
  why?: string;
}

/**
 * The rows a run of the files `files` is logged with: one per row and numbers, the same row in two files of an inlay being one,
 * with their minutes summed and both files named. Rows that cannot be logged are in `skipped`, with why.
 */
export function runGroups(files: RunFile[]): { logged: RunGroup[]; skipped: RunGroup[] } {
  const groups = new Map<string, RunGroup>();
  for (const r of files.flatMap((f) => f.rows)) {
    const key = JSON.stringify([r.toolId, r.row, r.at, r.why ?? null]);
    const had = groups.get(key);
    if (!had) {
      groups.set(key, { toolId: r.toolId, tool: r.tool, row: r.row, parts: [r.part], files: [r.file], minutes: r.minutes, at: r.at, changed: r.changed, cutOut: r.cutOut, ...(r.why ? { why: r.why } : {}) });
      continue;
    }
    if (!had.parts.includes(r.part)) had.parts.push(r.part);
    if (!had.files.includes(r.file)) had.files.push(r.file);
    if (r.minutes !== null) had.minutes = (had.minutes ?? 0) + r.minutes;
    had.cutOut ||= r.cutOut;
  }
  const all = [...groups.values()];
  return { logged: all.filter((g) => g.why === undefined), skipped: all.filter((g) => g.why !== undefined) };
}

/** Minutes as an entry keeps them: to a tenth, at least a tenth. */
export const entryMinutes = (minutes: number): number => Math.max(0.1, Math.round(minutes * 10) / 10);

/** What a run is logged as, beside its rows. */
export interface RunSaid {
  /** The project's and the step's names. */
  project: string;
  step: string;
  /** YYYY-MM-DD. */
  date: string;
  outcome?: CutResult["outcome"];
  /** The user's note; may be empty. */
  text: string;
  /** Running minutes that replace the simulated ones, by tool id and row; the first group of that row takes them. */
  minutes?: { toolId: string; row: string; minutes: number }[];
}

/** The entry a group is logged as. Minutes the user gave win; else the simulated ones, where it has its own. */
export function runEntry(group: RunGroup, said: RunSaid): CutResult {
  const given = said.minutes?.find((m) => m.toolId === group.toolId && m.row === group.row)?.minutes;
  const minutes = given ?? group.minutes;
  return {
    date: said.date,
    ...(said.outcome ? { outcome: said.outcome } : {}),
    at: group.at,
    ...(minutes !== null && minutes !== undefined ? { minutes: entryMinutes(minutes) } : {}),
    run: { project: said.project, step: said.step, files: [...group.files] },
    text: said.text.trim(),
  };
}

/**
 * Why a run cannot be written into the tool list as it is now, though it was read from it: a tool or a row of the run is gone
 * from it since, or a row ran longer than an entry holds. Null when it can be.
 */
export function runRefused(tools: Tool[], logged: RunGroup[], said: Pick<RunSaid, "minutes">): string | null {
  if (logged.length === 0) return "No row of the tool list is to be logged.";
  for (const g of logged) {
    const tool = tools.find((t) => t.id === g.toolId);
    if (!tool) return `"${g.tool}" is no longer in the tool list.`;
    if (!tool.cutting.some((c) => rowKey(c) === g.row)) return `"${g.tool}" has no ${g.row} row in the tool list now.`;
  }
  const taken = new Set<string>();
  for (const g of logged) {
    const key = JSON.stringify([g.toolId, g.row]);
    const given = taken.has(key) ? undefined : said.minutes?.find((m) => m.toolId === g.toolId && m.row === g.row)?.minutes;
    taken.add(key);
    const minutes = given ?? g.minutes;
    if (minutes !== null && entryMinutes(minutes) > MOST_RUN_MINUTES)
      return `"${g.tool}" ran ${fmt(entryMinutes(minutes))} min on its ${g.row} row in ${g.files.join(" and ")}, more than the ${MOST_RUN_MINUTES} an entry holds.`;
  }
  return null;
}

/**
 * The tool list with a run logged: one entry added to the log of each group's row, at the end. A row that two groups hold, at two
 * sets of numbers, gets one of each; minutes the user gave go to the first. Each logged group with its entry and the entry's place
 * in the row's log, counted from 0.
 */
export function withRun(tools: Tool[], logged: RunGroup[], said: RunSaid): { tools: Tool[]; entries: { group: RunGroup; entry: CutResult; place: number }[] } {
  const taken = new Set<string>();
  const entries = logged.map((group) => {
    const key = `${group.toolId}\n${group.row}`;
    const first = !taken.has(key);
    taken.add(key);
    return { group, entry: runEntry(group, first ? said : { ...said, minutes: undefined }) };
  });
  const placed: { group: RunGroup; entry: CutResult; place: number }[] = [];
  const out = tools.map((tool) => {
    const mine = entries.filter((e) => e.group.toolId === tool.id);
    if (mine.length === 0) return tool;
    return {
      ...tool,
      cutting: tool.cutting.map((c: CuttingSettings) => {
        const add = mine.filter((e) => e.group.row === rowKey(c));
        if (add.length === 0) return c;
        const log = c.log ?? [];
        add.forEach((e, i) => placed.push({ ...e, place: log.length + i }));
        return { ...c, log: [...log, ...add.map((e) => e.entry)] };
      }),
    };
  });
  // In the order of the groups.
  placed.sort((a, b) => logged.indexOf(a.group) - logged.indexOf(b.group));
  return { tools: out, entries: placed };
}

/**
 * Whether a project is another only in the logs its tools carry: files made from one are those of the other. Since the store keeps
 * the project when only logs change (`withSnapshots`), this is most often the same object; else every part but the tools must be
 * the same object, so that a drawing is never compared, and the tools are compared without their logs.
 */
export function sameButLogs(a: Project, b: Project): boolean {
  if (a === b) return true;
  const keys = new Set([...Object.keys(a), ...Object.keys(b)] as (keyof Project)[]);
  return [...keys].every((key) => a[key] === b[key] || (key === "tools" && sameToolsButLogs(a.tools, b.tools)));
}

/** Whether two log entries are one, whatever the order of their keys: an entry read back from a server has the core's. */
export function sameEntry(a: CutResult, b: CutResult): boolean {
  const sorted = (value: unknown): unknown =>
    Array.isArray(value)
      ? value.map(sorted)
      : value !== null && typeof value === "object"
        ? Object.fromEntries(
            Object.entries(value)
              .filter(([, v]) => v !== undefined)
              .sort(([x], [y]) => (x < y ? -1 : x > y ? 1 : 0))
              .map(([k, v]) => [k, sorted(v)]),
          )
        : value;
  return JSON.stringify(sorted(a)) === JSON.stringify(sorted(b));
}

/** A log entry in one line, as a row's log lists it: a run's minutes and where it came from (step, project) before the note. */
export function entryLine(entry: Pick<CutResult, "minutes" | "run" | "text">): string {
  return [
    entry.minutes !== undefined ? `${fmt(entry.minutes)} min` : null,
    entry.run ? `${entry.run.step}, ${entry.run.project}` : null,
    entry.text.trim() === "" ? null : entry.text,
  ]
    .filter((part): part is string => part !== null)
    .join(" · ");
}
