// What an agent's commands know of a thread on the bar: the pegs and drawn threads of a part (`model_faces`), a step's `task.peg`
// and `task.drawn` by their places in those lists, `task.size` by a table's name, and such a step read back. A step keeps the ends
// of its stretch or a point of the drawn thread, never an id. What a pick changes is the panel's (`pickedPeg`, `pickedDrawn`).

import type { BarThreadStep, GrooveList, PegList, PlacedModel, Project, Step, ThreadStandard } from "../core/types";
import { BAR_STARTS, drawnThreadOf, drawnWords, heldPeg, pickedDrawn, pickedPeg } from "../model/barThread";
import { along, type PartAnswer } from "../model/grooves";
import { grooveLists, pegLists } from "../model/live";
import { STANDARDS, tableLines, threadName, type ThreadLine } from "../model/threads";
import { NEEDS_THE_AXIS, partRefused } from "../model/turningNew";

type Refuse = (code: "not_found" | "invalid_input" | "failed", text: string) => Error;
type StepInput = { task?: Record<string, unknown> };

const r3 = (n: number) => Math.round(n * 1000) / 1000 + 0;

/** A drawn thread does not take these: its numbers are the drawing's. */
const NOT_OF_A_DRAWN = ["size", "diameter", "pitch", "hand", "starts", "fit", "from", "to", "peg"] as const;

const written = (name: string) => name.toLowerCase().replace(/×/g, "x").replace(/\s+/g, "");

/** The table's thread of a name, or undefined. */
export function lineNamed(name: string): { standard: ThreadStandard; line: ThreadLine } | undefined {
  for (const { standard } of STANDARDS) {
    const line = tableLines(standard).find((one) => written(one.name) === written(name));
    if (line) return { standard, line };
  }
  return undefined;
}

/** The pegs of a part as model_faces says them. */
export function pegRows(list: PegList) {
  return list.pegs.map((peg, id) => ({ id, from: r3(peg.from), to: r3(peg.to), across: r3(peg.across), threads: peg.threads.map(({ standard, name, diameter, pitch }) => ({ standard, name, diameter, pitch })) }));
}

/** The threads drawn on a part, as model_faces says them. */
export function drawnRows(list: GrooveList) {
  return list.threads.map((t, id) => ({ id, ...(t.name ? { name: t.name } : {}), across: r3(t.crest), root: r3(t.root), pitch: r3(t.pitch), lead: r3(t.lead), starts: t.starts, hand: t.hand, from: r3(t.from), to: r3(t.to), grooves: t.grooves }));
}

/** What model_faces says of the pegs and threads, beside the grooves. */
export function pegsAndThreads(grooves: PartAnswer<GrooveList>, pegs: PartAnswer<PegList>) {
  return { ...("list" in pegs ? { pegs: pegRows(pegs.list) } : { pegsRefused: pegs.refused }), ...("list" in grooves ? { threads: drawnRows(grooves.list) } : {}) };
}

const isId = (value: unknown) => typeof value === "number" && Number.isInteger(value);
const isNumber = (value: unknown) => typeof value === "number" && Number.isFinite(value);

/**
 * A step_add's or step_update's input for a thread on the bar, with `task.peg`, `task.drawn` and `task.size` made what the step
 * keeps. `step` is the step before the call.
 */
export async function barThreadGiven<I extends StepInput>(input: I, step: Step, project: Project, refuse: Refuse): Promise<I> {
  if (!input.task) return input;
  const task = step.task as BarThreadStep;
  const added = !project.steps.some((one) => one.id === step.id);
  const no = (why: string) => refuse("invalid_input", why);
  const { peg, size, drawn, ...rest } = input.task;
  // Off is said by leaving it out, as the page keeps it.
  if (rest.twice === false) rest.twice = null;
  if (rest.twice !== undefined && rest.twice !== null && rest.twice !== true) throw no("task.twice is true or false.");
  for (const key of ["from", "to"]) if (rest[key] !== undefined && rest[key] !== null && !isNumber(rest[key])) throw no(`task.${key} is a number of mm from the part's low end.`);
  for (const key of ["diameter", "pitch", "thinner", "ridge"]) if (rest[key] !== undefined && !isNumber(rest[key])) throw no(`task.${key} is a number.`);
  if (rest.starts !== undefined && !(isId(rest.starts) && (rest.starts as number) >= BAR_STARTS[0] && (rest.starts as number) <= BAR_STARTS[1]))
    throw no(`A thread on the bar has ${BAR_STARTS[0]} to ${BAR_STARTS[1]} starts: task.starts is a whole number.`);
  if (rest.hand !== undefined && rest.hand !== "right" && rest.hand !== "left") throw no('task.hand is "right" or "left".');
  if (rest.fit !== undefined && rest.fit !== "as_bought" && rest.fit !== "exact") throw no('task.fit is "as_bought" or "exact".');
  if (peg !== undefined && !isId(peg)) throw no("task.peg is the id of a peg, as model_faces lists them.");
  if (drawn !== undefined && drawn !== null && !isId(drawn)) throw no("task.drawn is the id of a drawn thread, as model_faces lists them, or null.");
  if (size !== undefined && typeof size !== "string") throw no('task.size is the name of a thread of the tables, as "M8×1.25".');

  const of = rest.model ?? task.model;
  // A drawn thread and a stretch are the part's own: another part starts with none.
  const stays = added || of === task.model;
  const cutDrawn = drawn !== undefined ? drawn !== null : peg === undefined && stays && task.drawn !== undefined;
  if (cutDrawn) {
    const given: Record<string, unknown> = { ...input.task };
    const taken = NOT_OF_A_DRAWN.filter((key) => given[key] !== undefined);
    if (taken.length > 0)
      throw no(`A thread drawn on the part is cut by the drawing's numbers: ${taken.map((key) => `task.${key}`).join(", ")} ${taken.length === 1 ? "is" : "are"} not taken. Leave ${taken.length === 1 ? "it" : "them"} out, or give task.drawn null for a thread by its numbers.`);
  }
  if (peg !== undefined && (rest.from !== undefined || rest.to !== undefined)) throw no("task.peg gives from and to: name the peg, or type the ends.");

  if (size !== undefined) {
    const found = lineNamed(size as string);
    if (!found) throw no(`"${size}" is no thread of the tables: name one as "M8×1.25" or "#10-32" (step_settings says which tables), or type task.diameter and task.pitch.`);
    const { diameter, pitch } = found.line;
    for (const [key, value] of [["diameter", diameter], ["pitch", pitch]] as const)
      if (rest[key] !== undefined && Math.abs((rest[key] as number) - value) > 1e-6) throw no(`task.size "${size}" has a ${key} of ${value}: leave task.${key} out, or leave task.size out.`);
    Object.assign(rest, { diameter, pitch });
  }

  if (peg !== undefined || (drawn !== undefined && drawn !== null)) {
    if (project.base.held !== "axis") throw no(NEEDS_THE_AXIS);
    const gone = partRefused(project, of);
    if (gone) throw no(gone);
    const model = project.design!.models!.find((one) => one.id === of)!;
    const at = (peg ?? drawn) as number;
    const answer = await (peg !== undefined ? pegLists : grooveLists).ask(project, model);
    if ("refused" in answer) throw no(answer.refused);
    const found = peg !== undefined ? (answer.list as PegList).pegs : (answer.list as GrooveList).threads;
    const what = peg !== undefined ? "peg" : "drawn thread";
    if (!found[at]) throw no(`${at} is no ${what} of "${model.name}", ${found.length === 0 ? "which has none" : `whose ${what}s are 0 to ${found.length - 1}`}: model_faces lists them.`);
    if (peg !== undefined) {
      const asked = { diameter: (rest.diameter as number | undefined) ?? task.diameter, pitch: (rest.pitch as number | undefined) ?? task.pitch };
      const { drawn: _drawn, ...picked } = pickedPeg((answer.list as PegList).pegs[at], asked);
      // A size the call names is kept.
      if (size !== undefined || rest.diameter !== undefined || rest.pitch !== undefined) Object.assign(rest, asked, { from: picked.from, to: picked.to });
      else Object.assign(rest, picked);
      if (task.drawn !== undefined) rest.drawn = null;
    } else rest.drawn = pickedDrawn((answer.list as GrooveList).threads[at]).drawn;
  } else if (drawn === null) rest.drawn = null;

  const end = (key: "from" | "to") => (rest[key] !== undefined ? (rest[key] as number | null) : stays ? task[key] : undefined);
  const [from, to] = [end("from"), end("to")];
  if (!cutDrawn && (rest.from !== undefined || rest.to !== undefined) && typeof from === "number" && typeof to === "number" && to - from < 0.001)
    throw no(`task.from must be less than task.to: ${from} and ${to} were given.`);
  return { ...input, task: rest };
}

/** A step as an agent is told of it, a thread on the bar with its drawn thread or its peg by its id. */
export async function withBarThread<D extends { id: string }>(described: D, project: Project): Promise<D> {
  const task = project.steps.find((one) => one.id === described.id)?.task;
  if (task?.type !== "bar_thread") return described;
  const model: PlacedModel | undefined = project.design?.models?.find((one) => one.id === task.model);
  const gone = "The part of this step is not in the drawing.";
  const told = { ...(described as unknown as { task: Record<string, unknown> }).task };
  if (task.drawn !== undefined) {
    // What a drawn thread does not use is not said.
    for (const key of ["diameter", "pitch", "hand", "starts", "fit", "from", "to", "drawn"]) delete told[key];
    const answer = model ? await grooveLists.ask(project, model) : { refused: gone };
    if ("refused" in answer) return { ...described, task: { ...told, stale: answer.refused } };
    const at = drawnThreadOf(answer.list, task.drawn);
    if (at < 0) return { ...described, task: { ...told, stale: "The picked thread is not there any more: pick it again, or give task.drawn null." } };
    return { ...described, task: { ...told, drawn: at, said: drawnWords(answer.list.threads[at]).detail } };
  }
  if (task.from === undefined || task.to === undefined) return { ...described, task: told };
  const answer = model ? await pegLists.ask(project, model) : { refused: gone };
  const onPeg = "list" in answer ? heldPeg(task, answer.list.pegs) : -1;
  return { ...described, task: { ...told, said: `${threadName(task.diameter, task.pitch)}, ${along(task.from)} to ${along(task.to)} mm`, ...(onPeg >= 0 ? { onPeg } : {}) } };
}
