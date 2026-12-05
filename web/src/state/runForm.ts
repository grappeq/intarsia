// The page's form to log a run of a step's files, as plain data: which files are ticked, the minutes of each row as typed, and
// what is logged from them. Free of the window; the dialog (components/LogRunDialog.tsx) draws it.

import type { CutResult, Part, Project, Step } from "../core/types";
import { entryMinutes, LEAST_RUN_MINUTES, MOST_RUN_MINUTES, runGroups, sameButLogs, type RunFile, type RunGroup, type RunRow, type RunSaid } from "./runLog";
import { fmt, isSuppressed } from "./model";

/** The menu's "Log a run…", which stands with "Export its G-code" (not for a step done by hand): off while files are being made and for a suppressed step. */
export function logRunItem(step: Step, steps: Step[], working: boolean): { disabled: boolean; title?: string } {
  const suppressed = isSuppressed(step, steps);
  return { disabled: working || suppressed, ...(suppressed ? { title: "It is suppressed: there is no file for it." } : {}) };
}

/** What the form holds. */
export interface RunForm {
  /** The parts whose files are unticked. */
  off: Part[];
  /** Minutes as typed, by `rowId`; a row not typed in keeps its simulated minutes. */
  typed: Record<string, string>;
  /** Left out: the entries say only the run. */
  outcome?: CutResult["outcome"];
  text: string;
  /** YYYY-MM-DD. */
  date: string;
}

export const startForm = (date: string): RunForm => ({ off: [], typed: {}, text: "", date });

/** A row of a file, told from the others: its part, tool, row and numbers. */
export const rowId = (r: RunRow): string => JSON.stringify([r.part, r.toolId, r.row, r.at]);

/** Whether a row has a field of minutes: one that can be logged and has minutes of its own (not counted with another row). */
export const hasField = (r: RunRow): boolean => r.why === undefined && r.minutes !== null;

/** The minutes a field shows: as typed, else the simulated, kept to a tenth. Null for a row without a field. */
export function shownMinutes(r: RunRow, form: RunForm): string | null {
  if (!hasField(r)) return null;
  return form.typed[rowId(r)] ?? fmt(entryMinutes(r.minutes as number));
}

/** Minutes typed, when they can be logged: a plain number of at least a tenth and at most the limit. */
export function minutesTyped(text: string): number | null {
  const t = text.trim();
  if (!/^\d+([.,]\d*)?$|^[.,]\d+$/.test(t)) return null;
  const n = Number(t.replace(",", "."));
  return n >= LEAST_RUN_MINUTES && n <= MOST_RUN_MINUTES ? n : null;
}

/** Minutes as the form shows them: to a tenth. */
export const minutesShown = (minutes: number): string => fmt(Math.round(minutes * 10) / 10);

/** What the choice of no outcome is called when an entry is corrected: a run's says only the run, as the run's form does. */
export const noOutcomeSaid = (entry: Pick<CutResult, "run"> | undefined): string => (entry?.run ? "only the run" : "only a note");

/** A file's simulated minutes: its rows' own, summed. */
export const fileMinutes = (file: RunFile): number => file.rows.reduce((sum, r) => sum + (r.minutes ?? 0), 0);

/** The short reason a row cannot be logged, in place of its field. */
export function rowCause(r: RunRow): string | null {
  if (r.why === undefined) return null;
  return r.cause === "project only" ? "not in the tool list: not logged" : r.cause === "no project row" ? "no such row in the project: not logged" : "no such row in the tool list: not logged";
}

/** What the form logs: the rows of the ticked files, with the minutes typed in place of the simulated. */
export interface FormRun {
  logged: RunGroup[];
  skipped: RunGroup[];
  /** The rows whose minutes cannot be logged as typed, or whose sum over the files is over the limit, by `rowId`. */
  bad: string[];
  /** Whether "Log the run" can be pressed. */
  ok: boolean;
}

export function formRun(files: RunFile[], form: RunForm): FormRun {
  const ticked = files.filter((f) => !form.off.includes(f.part));
  const bad: string[] = [];
  const rows = ticked.map((f) => ({
    ...f,
    rows: f.rows.map((r) => {
      const typed = form.typed[rowId(r)];
      if (!hasField(r) || typed === undefined) return r;
      const minutes = minutesTyped(typed);
      if (minutes === null) {
        bad.push(rowId(r));
        return r;
      }
      return { ...r, minutes };
    }),
  }));
  const { logged, skipped } = runGroups(rows);
  // A row whose minutes over its files come to more than an entry holds: each of its fields is marked.
  for (const g of logged) {
    if (g.minutes === null || entryMinutes(g.minutes) <= MOST_RUN_MINUTES) continue;
    for (const r of rows.flatMap((f) => f.rows))
      if (hasField(r) && r.toolId === g.toolId && r.row === g.row && JSON.stringify(r.at) === JSON.stringify(g.at) && !bad.includes(rowId(r))) bad.push(rowId(r));
  }
  return { logged, skipped, bad, ok: ticked.length > 0 && logged.length > 0 && bad.length === 0 && form.date !== "" };
}

/** "1 entry", "4 entries". */
export const entriesSaid = (n: number): string => `${n} ${n === 1 ? "entry" : "entries"}`;

/** What the run is logged as, beside its rows. */
export function formSaid(form: RunForm, project: string, step: string): RunSaid {
  return { project, step, date: form.date, ...(form.outcome ? { outcome: form.outcome } : {}), text: form.text.trim() };
}

/**
 * Whether the form of a run stays open, as the project is now: the same project, with the step, the same but for its tools' logs
 * as when the form opened. Else what it would log is of what was.
 */
export function formStays(opened: Project, now: Project, stepId: string): boolean {
  return opened.id === now.id && now.steps.some((s) => s.id === stepId) && sameButLogs(opened, now);
}

/** The lines the page says. */
export const runSaid = {
  /** A line that says a run was not logged. */
  isRefusal: (notice: { kind: string; text: string }) => notice.kind === "error" && notice.text.startsWith("The run of \""),
  notLogged: (step: string, why: string) => `The run of "${step}" was not logged. ${why}`.trim(),
  logged: (step: string, entries: number) => `Logged the run of "${step}": ${entriesSaid(entries)}.`,
  notKept: (step: string) => `The run of "${step}" was not logged with every row: the tool list was changed elsewhere at the same moment.`,
};
