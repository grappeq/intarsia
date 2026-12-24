// A part is given to the core once, and the core keeps it: its triangles are
// megabytes, and what is worked out from them is asked for again and again,
// for each side and each turn. The core's worker may be started anew at any
// time, and then has nothing; and it holds only so many parts. Whoever asks
// finds out from the answer that the part is not there, and asks again with
// the part in hand: the part and the question go together then, so that
// nothing can come between the giving and the asking. Free of the window and
// the core, so that it can be tested.

import type { PartName } from "./scaledPart";

/** What the core answers when it is asked about a part it was not given, or no longer holds. */
export const NOT_GIVEN = "This part has not been given to the core.";

/** The most parts the core holds at once. One more, and the one used longest ago goes. */
export const MOST_GIVEN = 6;

/** The core's side: the parts it was given, by their names (`partName`): one file at two sizes is two parts. */
export function createGiven<T>(most = MOST_GIVEN) {
  const held = new Map<PartName, T>();
  /** Keeps a part as the one used last. A map gives its keys in the order they were set: the first is the one used longest ago. */
  function give(name: PartName, part: T): void {
    held.delete(name);
    held.set(name, part);
    while (held.size > most) held.delete(held.keys().next().value as PartName);
  }
  return {
    give,
    /**
     * The part under a name, for a question about it. With `part`, what the asker has in hand, that is kept first, and is
     * what is given back. Without, it fails with `NOT_GIVEN` when the core holds none.
     */
    of(name: PartName, part?: T): T {
      const mine = part ?? held.get(name);
      if (mine === undefined) throw new Error(NOT_GIVEN);
      // Asked about, it is the one used last.
      give(name, mine);
      return mine;
    },
    has: (name: PartName): boolean => held.has(name),
  };
}

/**
 * The page's side: asks the core something about a part, first without the part, and when the core answers that it does not hold
 * it, once more with it. `ask` is told whether to send the part along. Any other failure, and one of the second asking, is passed
 * on.
 */
export async function withGiven<T>(ask: (withPart: boolean) => Promise<T>): Promise<T> {
  try {
    return await ask(false);
  } catch (error) {
    if (!(error instanceof Error) || !error.message.includes(NOT_GIVEN)) throw error;
  }
  return ask(true);
}
