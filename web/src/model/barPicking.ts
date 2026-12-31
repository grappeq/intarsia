// What a click on the part does while a thread on the bar is open: a peg or a drawn thread is picked, as its row in the panel does.
// Also the picking of a drawn thread's grooves all at once, for the Grooves panel and for a click with no step open. Free of the window.

import type { GrooveList, Peg, PegList, BarThreadStep, DrawnThread } from "../core/types";
import { pickRows } from "./barThread";
import { ANOTHER_KIND, grooveOfPick, pickedGrooves, type P3 } from "./grooves";
import type { PartPicking } from "./partPicking";

/** What the pointer says of a triangle that is neither a peg nor a drawn thread. */
export const NEITHER = "Not a peg or a drawn thread";
export const UNLISTED = "This part cannot be listed: the panel says why";
export const ANOTHER_PART = "Another part: choose it under Part";
export const READING = "Still reading the part's pegs and threads: click again in a moment";

/** Whether all a drawn thread's grooves are among those picked. */
export function threadPicked(list: GrooveList, picked: readonly P3[], thread: Pick<DrawnThread, "grooves">): boolean {
  const there = new Set(pickedGrooves(list, picked));
  return thread.grooves.every((groove) => there.has(groove));
}

/**
 * The picked points after a click on a drawn thread, all its starts at once: taken out where all are in, else those missing added.
 * Refused where a groove of another kind is picked. Points that are no groove of the list now go with it.
 */
export function clickThread(list: GrooveList, picked: readonly P3[], thread: Pick<DrawnThread, "grooves">): { picked: P3[] } | { refused: string } {
  const still = picked.filter((point) => grooveOfPick(list, point) >= 0);
  const own = new Set(thread.grooves);
  if (threadPicked(list, still, thread)) return { picked: still.filter((point) => !own.has(grooveOfPick(list, point))) };
  const kind = list.grooves[thread.grooves[0]].alike;
  if (still.some((point) => list.grooves[grooveOfPick(list, point)].alike !== kind)) return { refused: ANOTHER_KIND };
  const there = new Set(pickedGrooves(list, still));
  return { picked: [...still, ...thread.grooves.filter((groove) => !there.has(groove)).map((groove) => list.grooves[groove].at)] };
}

export interface BarPickingInput {
  model: number;
  /** A change of it means the parts are to be lit anew. */
  key: string;
  /** Null while either list is not known. */
  lists: { grooves: GrooveList | null; pegs: PegList | null } | null;
  /** The core would not list the part's pegs or grooves. */
  refused: boolean;
  task: BarThreadStep;
  /** By triangle of the step's part, its drawn thread from 1 (`threadTriangles`). */
  threads: Uint16Array | null;
  /** The key of the row pointed at, or null. */
  pointed: string | null;
  choose(change: Partial<BarThreadStep>): void;
  /** A place in the view is pointed at, by its row's key, or none is. */
  onPointed?(key: string | null): void;
}

/** A pick here is a row of `pickRows`, by its place: the drawn threads first, then the pegs. */
export function barThreadPicking(input: BarPickingInput): PartPicking {
  const list = input.lists?.grooves ?? null;
  const pegs: Peg[] = input.lists?.pegs?.pegs ?? [];
  const threads = list?.threads.length ?? 0;
  const rows = input.lists ? pickRows(input.task, list, pegs) : [];
  const places = threads + pegs.length;
  const placeAt = (triangle: number) => {
    const thread = (input.threads?.[triangle] ?? 0) - 1;
    if (thread >= 0 && thread < threads) return thread;
    const peg = (input.lists?.pegs?.of[triangle] ?? 0) - 1;
    return peg >= 0 ? threads + peg : -1;
  };
  return {
    through: false,
    key: `bar:${input.model}:${input.pointed}:${input.key}`,
    hit(part, triangle) {
      if (part !== input.model) return { reason: ANOTHER_PART };
      if (!input.lists) return { reason: READING };
      const at = placeAt(triangle);
      // With one list refused what the other holds can still be picked.
      return at < 0 ? { reason: input.refused ? UNLISTED : NEITHER } : { pick: at };
    },
    looks(part, count, hot) {
      const looks = new Uint8Array(count);
      if (part !== input.model) return looks;
      for (let i = 0; i < count; i++) {
        const at = placeAt(i);
        if (at < 0 || at >= places) continue;
        if (at === hot || rows[at].key === input.pointed) looks[i] = 2;
        else if (rows[at].on) looks[i] = 1;
      }
      return looks;
    },
    click(part, pick) {
      const row = rows[pick];
      // Picking what is picked already changes nothing, so there is nothing to undo.
      if (part === input.model && row && !row.on) input.choose(row.change);
    },
    point(hot) {
      input.onPointed?.(hot && hot.part === input.model ? (rows[hot.pick]?.key ?? null) : null);
    },
  };
}
