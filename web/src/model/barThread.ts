// What the panel of a thread on the bar works out: the rows of pegs and drawn threads and what a pick changes, the ends of the
// stretch, the facts it says, and the lines of a part's card for drawn threads no step cuts. Free of the window and of the core.

import type { BarThreadFacts, BarThreadStep, DrawnThread, GrooveList, Peg, Project, ThreadStandard } from "../core/types";
import type { Figures } from "./cardGroups";
import { along, choiceFor, grooveOfPick, pickedGrooves, type GrooveChoice, type GrooveLine } from "./grooves";
import { STANDARDS, threadLine, threadName } from "./threads";
import { RANGES, SHORTEST, stretchOf } from "./turningPanel";

/** The ranges the core reads of a thread on the bar besides those of a thread in a hole (`BarThread::validate`). */
export const BAR_STARTS = [1, 8] as const;
export const BAR_THINNER = [-0.2, 0.5] as const;
export const BAR_RIDGE = [0.005, 0.5] as const;

/** A V cutter is for a thread where it is this sharp or sharper, degrees. */
export const FLANKS = 60;

/** How far a stretch's end may lie past a peg's own and still be on it, mm. */
const SAME_PLACE = 0.01;

const hundredth = (n: number) => Math.round(n * 100) / 100;
const mm = (n: number) => `${hundredth(n)}`;

/** The thread drawn on the part that the step holds, by its place in the list, or -1: none, or not there any more. */
export function drawnThreadOf(list: GrooveList, drawn: BarThreadStep["drawn"]): number {
  if (!drawn) return -1;
  const groove = grooveOfPick(list, drawn);
  return groove < 0 ? -1 : list.threads.findIndex((thread) => thread.grooves.includes(groove));
}

/** Which peg the step's own stretch lies on, or -1. A drawn thread is on none. */
export function heldPeg(task: Pick<BarThreadStep, "drawn" | "from" | "to">, pegs: readonly Pick<Peg, "from" | "to">[]): number {
  const { from, to } = task;
  if (task.drawn || from === undefined || to === undefined) return -1;
  return pegs.findIndex((peg) => from >= peg.from - SAME_PLACE && to <= peg.to + SAME_PLACE);
}

/** The thread a peg offers: that of the table the size is from now, else of the first table that has one. */
export function threadForPeg(peg: Pick<Peg, "threads">, task: Pick<BarThreadStep, "diameter" | "pitch">): Peg["threads"][number] | undefined {
  const now: ThreadStandard | undefined = threadLine(task.diameter, task.pitch)?.standard;
  const order = [...(now ? [now] : []), ...STANDARDS.map((s) => s.standard)];
  for (const standard of order) {
    const found = peg.threads.find((one) => one.standard === standard);
    if (found) return found;
  }
  return undefined;
}

/** The step's change that puts its thread on a peg: the peg's own ends, and the thread it offers where it offers one. */
export function pickedPeg(peg: Peg, task: Pick<BarThreadStep, "diameter" | "pitch">): Partial<BarThreadStep> {
  const thread = threadForPeg(peg, task);
  return { drawn: undefined, from: peg.from, to: peg.to, ...(thread ? { diameter: thread.diameter, pitch: thread.pitch } : {}) };
}

/** The step's change that cuts a thread as the part has it. Its numbers are the drawing's: what is typed is kept. */
export const pickedDrawn = (thread: Pick<DrawnThread, "at">): Partial<BarThreadStep> => ({ drawn: thread.at });

export interface PickRow {
  key: string;
  title: string;
  detail: string;
  on: boolean;
  change: Partial<BarThreadStep>;
}

const handWords = (hand: DrawnThread["hand"]) => `${hand} hand`;
const startsWords = (starts: number) => (starts > 1 ? `, ${starts} starts` : "");

export function drawnWords(thread: DrawnThread): { title: string; detail: string } {
  const size = thread.name ?? `${mm(thread.crest)} mm, pitch ${mm(thread.pitch)}`;
  return { title: "The thread on the part", detail: `${size}, ${handWords(thread.hand)}${startsWords(thread.starts)}, ${along(thread.from)} to ${along(thread.to)} mm` };
}

export function pegWords(peg: Peg, task: Pick<BarThreadStep, "diameter" | "pitch">): { title: string; detail: string } {
  const thread = threadForPeg(peg, task);
  return { title: `Peg ${mm(peg.across)} mm across`, detail: `${along(peg.from)} to ${along(peg.to)} mm, ${thread ? thread.name : "thicker than the tables"}` };
}

/**
 * The rows the panel offers to choose from: the threads drawn on the part, its pegs, and, where a thread is drawn, the way back to
 * one by its numbers.
 */
export function pickRows(task: BarThreadStep, list: GrooveList | null, pegs: readonly Peg[]): PickRow[] {
  const threads = list?.threads ?? [];
  const drawn = list ? drawnThreadOf(list, task.drawn) : -1;
  const peg = heldPeg(task, pegs);
  const rows: PickRow[] = threads.map((thread, i) => ({ key: `drawn-${i}`, ...drawnWords(thread), on: i === drawn, change: pickedDrawn(thread) }));
  rows.push(...pegs.map((one, i) => ({ key: `peg-${i}`, ...pegWords(one, task), on: i === peg, change: pickedPeg(one, task) })));
  // Of a drawn thread that is gone it is the way out.
  if (threads.length > 0 || (list && task.drawn)) rows.push({ key: "numbers", title: "Another, by its numbers", detail: "from the table or typed", on: !task.drawn && peg < 0, change: { drawn: undefined } });
  return rows;
}

/** A stretch dragged to `value`: both ends are said, within the part and short of one another. */
export function withThreadEnd(task: { from?: number; to?: number }, which: "from" | "to", value: number, length: number): { from: number; to: number } {
  const [from, to] = stretchOf(task, length);
  const at = which === "from" ? Math.max(0, Math.min(value, to - SHORTEST)) : Math.min(length, Math.max(value, from + SHORTEST));
  return { from: hundredth(from), to: hundredth(to), [which]: hundredth(at) };
}

/** A typed end, or false where it cannot be taken: out of the range, or not before (after) the other. */
export function typedThreadEnd(task: { from?: number; to?: number }, which: "from" | "to", value: number | undefined): { from: number | undefined; to: number | undefined } | false {
  if (value !== undefined && (value < RANGES.stretch[0] || value > RANGES.stretch[1])) return false;
  const next = { from: task.from, to: task.to, [which]: value };
  return next.from !== undefined && next.to !== undefined && next.to - next.from < 0.001 ? false : next;
}

/** The numbers of a drawn thread, as the panel shows them. */
export function drawnFacts(thread: DrawnThread): { label: string; value: string }[] {
  return [
    { label: "Thread", value: thread.name ?? "Not in the tables" },
    { label: "Pitch", value: `${mm(thread.pitch)} mm` },
    { label: "Hand", value: thread.hand === "right" ? "Right" : "Left" },
    { label: "Starts", value: `${thread.starts}` },
    { label: "Across", value: `${mm(thread.crest)} mm` },
    { label: "At the root", value: `${mm(thread.root)} mm` },
  ];
}

/** How far a thread stays short of its stretch before it is said, mm. */
const SHORT = 0.05;

/**
 * What the core's facts say in figures: the passes, and how much of the stretch has no thread at each end, a shoulder where the part
 * stands higher just past it (`radiusAt`, mm from the axis at a place along the part).
 */
export function factLines(facts: BarThreadFacts, radiusAt: ((place: number) => number) | null): { label: string; value: string }[] {
  const lines: { label: string; value: string }[] = [];
  if (facts.passes !== null) lines.push({ label: "Passes in each groove", value: facts.depths === null ? `${facts.passes}` : `${facts.passes}, in ${facts.depths} depth${facts.depths === 1 ? "" : "s"}` });
  const { peg, v } = facts;
  if (peg && v?.whole) {
    const short = [
      { gap: v.whole[0] - peg.from, past: peg.from - 0.05, end: "From" },
      { gap: peg.to - v.whole[1], past: peg.to + 0.05, end: "To" },
    ].filter((one) => one.gap > SHORT);
    const shoulder = (one: { past: number }) => !!radiusAt && radiusAt(one.past) > peg.across / 2 + 0.02;
    // Each line by a name of its own: with a shoulder at both ends, by the end.
    const alone = short.filter(shoulder).length === 1;
    for (const one of short) {
      lines.push({ label: alone && shoulder(one) ? "Without thread at the shoulder" : `Without thread at ${one.end}`, value: `up to ${mm(one.gap)} mm` });
    }
  }
  return lines;
}

/** What the answer of `barThreadFacts` hangs on: the step and what stands above it, its part, the bar, the machine's axis and its cutter. */
export function factsKey(project: Project, stepId: string): string {
  const at = project.steps.findIndex((step) => step.id === stepId);
  const task = project.steps[at]?.task;
  const tool = task && task.type === "bar_thread" ? project.tools.find((t) => t.id === task.toolId) : undefined;
  return JSON.stringify([project.id, project.steps.slice(0, at + 1), tool, project.design?.models, project.base, project.machine.axis, project.design?.width, project.design?.height, project.design?.scale, project.design?.mirror]);
}

/**
 * The lines of a part's card for drawn threads no step cuts: a step of grooves that picks every groove of one cuts it too. Only
 * where a step that turns grooves or a thread of the part is in the list, or a groove of it is picked. As `grooveLines` does.
 */
export function threadLines(project: Pick<Project, "id" | "design" | "steps">, model: number, list: GrooveList, choice: GrooveChoice | null): GrooveLine[] {
  const steps = project.steps.filter((step) => (step.task.type === "grooves" || step.task.type === "bar_thread") && step.task.model === model);
  if (steps.length === 0 && choiceFor(choice, project)?.model !== model) return [];
  const working = steps.filter((step) => !step.suppressed);
  return list.threads.flatMap((thread, i) => {
    const cut = working.some(({ task }) => {
      if (task.type === "bar_thread") return drawnThreadOf(list, task.drawn) === i;
      if (task.type !== "grooves") return false;
      const picked = new Set(pickedGrooves(list, task.picked));
      return thread.grooves.every((groove) => picked.has(groove));
    });
    if (cut) return [];
    const where = `${along(thread.from)} to ${along(thread.to)} mm`;
    const what = thread.name ? `${thread.name} thread` : "A thread";
    const figures: Figures = { count: 1, from: along(thread.from), to: along(thread.to) };
    return [{ key: `bar-thread-${i}`, tone: "plain" as const, help: "bar-thread" as const, text: `${what}, ${where}: no step cuts it`, row: { label: `${what} no step cuts`, value: where }, figures }];
  });
}

/** The size a thread on the bar is named by where it is said in a line. */
export const barThreadName = (task: Pick<BarThreadStep, "diameter" | "pitch">): string => threadName(task.diameter, task.pitch);
