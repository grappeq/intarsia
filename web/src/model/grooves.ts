// The grooves of a part on the 4th axis as they are picked (`modelGrooves`): what a picked point is of, a click, the rest of a kind,
// the panel's row, the lines of the part's card, the step a button adds, and the lists kept of the parts. Free of the window.

import type { GrooveList, PlacedModel, Project, Setup, Step, Tool } from "../core/types";
import type { Figures } from "./cardGroups";
import { newTurningStep } from "./turningNew";
import { partForButton } from "./turningPanel";
import { partWords, type Named } from "./partName";

export type P3 = [number, number, number];

/** A part's list, or why the core would not have the part. */
export type PartAnswer<L> = { list: L } | { refused: string };
export type GrooveAnswer = PartAnswer<GrooveList>;

/** What the pointer says of a groove of another kind than those picked: one step holds one kind. */
export const ANOTHER_KIND = "Another kind of groove: add a step for it";

/**
 * The groove a picked point is of, by its place in the list: the one whose `at` is the nearest, if within half that groove's width.
 * -1 where the groove is not there any more. The core takes a picked point by the same rule.
 */
export function grooveOfPick(list: GrooveList, point: P3): number {
  let nearest = -1;
  let least = Infinity;
  list.grooves.forEach((groove, i) => {
    const off = Math.hypot(...groove.at.map((v, k) => v - point[k]));
    if (off < least) [nearest, least] = [i, off];
  });
  return nearest >= 0 && least <= list.grooves[nearest].width / 2 ? nearest : -1;
}

/** The grooves of the list that are picked, by their places in it, in the order picked. */
export const pickedGrooves = (list: GrooveList, picked: readonly P3[]): number[] => [...new Set(picked.map((point) => grooveOfPick(list, point)).filter((i) => i >= 0))];

/**
 * The picked points after a click on the groove `at`: taken out where it is in, else added. Refused where a groove of another kind is
 * picked. Points that are no groove of the list now go with any click that changes the list.
 */
export function clickGroove(list: GrooveList, picked: readonly P3[], at: number): { picked: P3[] } | { refused: string } {
  const still = picked.filter((point) => grooveOfPick(list, point) >= 0);
  const rest = still.filter((point) => grooveOfPick(list, point) !== at);
  if (rest.length < still.length) return { picked: rest };
  if (still.some((point) => list.grooves[grooveOfPick(list, point)].alike !== list.grooves[at].alike)) return { refused: ANOTHER_KIND };
  return { picked: [...still, list.grooves[at].at] };
}

/** `picked` with every other groove of the same kind as the one picked last added after it. */
export function withAllGrooves(list: GrooveList, picked: readonly P3[]): P3[] {
  const of = pickedGrooves(list, picked);
  if (of.length === 0) return [...picked];
  const kind = list.grooves[of[of.length - 1]].alike;
  const have = new Set(of);
  return [...picked, ...list.grooves.flatMap((groove, i) => (groove.alike === kind && !have.has(i) ? [groove.at] : []))];
}

export const groovesWords = (count: number): string => `${count} groove${count === 1 ? "" : "s"}`;

/** One decimal, as a place along the bar is said. */
export const along = (mm: number): string => `${Math.round(mm * 10) / 10 + 0}`;

export interface GrooveRow {
  /** Picked grooves that are there, and picked points that are no groove now. */
  count: number;
  gone: number;
  /** Of those there: the least start and the greatest end along the bar, and the size of their kind; undefined with none. */
  from?: number;
  to?: number;
  deep?: number;
  wide?: number;
  /** How many more of the same kind there are. */
  more: number;
}

/** What the panel says of a step's picked points. */
export function grooveRow(list: GrooveList, picked: readonly P3[]): GrooveRow {
  const there = pickedGrooves(list, picked).map((i) => list.grooves[i]);
  const gone = picked.filter((point) => grooveOfPick(list, point) < 0).length;
  if (there.length === 0) return { count: 0, gone, more: 0 };
  return {
    count: there.length,
    gone,
    from: Math.min(...there.map((g) => g.from)),
    to: Math.max(...there.map((g) => g.to)),
    deep: there[0].depth,
    wide: there[0].width,
    more: withAllGrooves(list, picked).length - picked.length,
  };
}

/** `picked` without the points that are no groove now. */
export const withoutGone = (list: GrooveList, picked: readonly P3[]): P3[] => picked.filter((point) => grooveOfPick(list, point) >= 0);

/** What was picked with no step open, of one part. */
export interface GrooveChoice {
  project: string;
  model: number;
  picked: P3[];
}

/** The choice as it counts for a project: of it, of a part it still has, and not empty. */
export function choiceFor(choice: GrooveChoice | null, project: Pick<Project, "id" | "design">): GrooveChoice | null {
  return choice && choice.project === project.id && choice.picked.length > 0 && project.design?.models?.some((m) => m.id === choice.model) ? choice : null;
}

export interface GrooveLine {
  key: string;
  tone: "plain";
  /** The card's help of the row; grooves where left out. */
  help?: "bar-thread";
  text: string;
  /** The words as a part's opened row sets them: what at the left, where along at the right. */
  row?: { label: string; value?: string };
  figures?: Figures;
}

/**
 * The lines of a part's card for grooves no step cuts, one to a kind, counted over the steps not suppressed. Only where a step of
 * grooves of the part is in the list or a groove of it is picked: flats that are listed as grooves may be cut as faces.
 */
export function grooveLines(project: Pick<Project, "id" | "design" | "steps">, model: number, list: GrooveList, choice: GrooveChoice | null): GrooveLine[] {
  const steps = project.steps.flatMap((step) => (step.task.type === "grooves" && step.task.model === model ? [{ step, task: step.task }] : []));
  if (steps.length === 0 && choiceFor(choice, project)?.model !== model) return [];
  const cut = new Set(steps.flatMap(({ step, task }) => (step.suppressed ? [] : pickedGrooves(list, task.picked))));
  // A drawn thread's grooves are told as the thread (`threadLines`), not twice.
  const threaded = new Set(list.threads.flatMap((thread) => thread.grooves));
  const kinds = new Map<number, GrooveList["grooves"]>();
  list.grooves.forEach((groove, i) => {
    if (!cut.has(i) && !threaded.has(i)) kinds.set(groove.alike, [...(kinds.get(groove.alike) ?? []), groove]);
  });
  return [...kinds].map(([kind, grooves]) => ({
    key: `grooves-${kind}`,
    tone: "plain" as const,
    text: `${groovesWords(grooves.length)}, ${along(Math.min(...grooves.map((g) => g.from)))} to ${along(Math.max(...grooves.map((g) => g.to)))} mm: no step cuts ${grooves.length === 1 ? "it" : "them"}`,
    row: { label: `${groovesWords(grooves.length)} no step cuts`, value: `${along(Math.min(...grooves.map((g) => g.from)))} to ${along(Math.max(...grooves.map((g) => g.to)))} mm` },
    figures: { count: grooves.length, from: along(Math.min(...grooves.map((g) => g.from))), to: along(Math.max(...grooves.map((g) => g.to))) },
  }));
}

/** The kinds of mill that cut a groove. */
export const GROOVE_MILLS = ["flat_end", "ball_end", "v_bit"] as const;

/** The mills of `tools` that can cut a groove. */
export const grooveMills = (tools: readonly Tool[]): Tool[] => tools.filter((t) => (GROOVE_MILLS as readonly string[]).includes(t.kind));

/** What a step's panel says of a part whose list has no groove: the part is chosen above it, and the hollows are listed below. */
export const NO_GROOVE_HERE = "No groove was found on this part.";

/** Why no step of grooves is added for a part whose list has none, with the first hollow that is not cut. */
export function noGrooveWords(project: Pick<Project, "design">, model: PlacedModel, list: GrooveList): string {
  const why = list.cannot[0]?.why;
  return `No groove was found on "${partWords((project.design?.models ?? []) as Named[], model.id, model.name)}".${why ? ` ${why}` : ""}`;
}

/**
 * The step the Grooves button adds: with what was picked in 3D, of its part, else empty, of the part a shape of which is selected or
 * of the first one; with the only mill that can cut a groove chosen. Refused where the part has no groove at all. What was picked
 * counts as nothing picked where none of it is there any more.
 */
export async function addedGrooves(
  project: Project,
  setup: Setup,
  selection: readonly number[],
  tools: readonly Tool[],
  choice: GrooveChoice | null,
  listOf: (model: PlacedModel) => Promise<GrooveAnswer>,
): Promise<{ step: Step } | { refused: string }> {
  const chosen = choiceFor(choice, project);
  const made = newTurningStep("grooves", project, setup, chosen?.model ?? partForButton(project, selection));
  if ("refused" in made) return made;
  const task = made.step.task;
  if (task.type !== "grooves") return made;
  const models = project.design!.models!;
  const model = models.find((m) => m.id === task.model)!;
  const answer = await listOf(model);
  if ("list" in answer) {
    if (chosen) {
      task.picked = withoutGone(answer.list, chosen.picked);
      if (task.picked.length === 0) return addedGrooves(project, setup, selection, tools, null, listOf);
    } else if (answer.list.grooves.length === 0) return { refused: noGrooveWords(project, model, answer.list) };
  } else if (chosen) task.picked = chosen.picked;
  const mills = grooveMills(tools);
  if (mills.length === 1) task.clearingToolIds = [mills[0].id];
  return made;
}

/** What `making` comes to, or null where another project than `asked` is open by then: it is not for that one. */
export async function whereAsked<T>(asked: string, openNow: () => string, making: Promise<T>): Promise<T | null> {
  const made = await making;
  return openNow() === asked ? made : null;
}

/** What a list depends on, as a text: the part as placed, the bar and the machine's axis. Not the steps, so that picking asks nothing. */
export const grooveKey = (project: Project, model: PlacedModel): string =>
  JSON.stringify([project.id, model, project.base, project.machine.axis, project.design?.width, project.design?.height, project.design?.scale, project.design?.mirror]);

/** The most lists kept at once. */
const KEPT = 32;

/** The lists of the parts, each worked out once for a part and its placing (0.3 s or more): asked for when wanted, and heard of. */
export function createGrooveLists<L = GrooveList>(ask: (project: Project, model: PlacedModel) => Promise<L>) {
  const known = new Map<string, PartAnswer<L>>();
  const asked = new Map<string, Promise<PartAnswer<L>>>();
  const hearers = new Set<() => void>();
  let looks = 0;
  return {
    get: (project: Project, model: PlacedModel): PartAnswer<L> | undefined => known.get(grooveKey(project, model)),
    ask(project: Project, model: PlacedModel): Promise<PartAnswer<L>> {
      const key = grooveKey(project, model);
      const had = known.get(key);
      if (had) return Promise.resolve(had);
      let going = asked.get(key);
      if (!going) {
        going = ask(project, model)
          .then(
            (list): PartAnswer<L> => ({ list }),
            (error: unknown): PartAnswer<L> => ({ refused: error instanceof Error ? error.message : String(error) }),
          )
          .then((answer) => {
            asked.delete(key);
            known.set(key, answer);
            while (known.size > KEPT) known.delete(known.keys().next().value as string);
            looks++;
            for (const hearer of [...hearers]) hearer();
            return answer;
          });
        asked.set(key, going);
      }
      return going;
    },
    /** Forgets what was refused, so that it is asked again: for when a model's file has been brought. */
    lookAgain(): void {
      for (const [key, answer] of known) if ("refused" in answer) known.delete(key);
      looks++;
      for (const hearer of [...hearers]) hearer();
    },
    hear(hearer: () => void): () => void {
      hearers.add(hearer);
      return () => void hearers.delete(hearer);
    },
    looks: () => looks,
  };
}
