// Numbers typed while a change is being made, each made in its turn: what is under way is made alone, those typed meanwhile wait,
// and each is counted on what is there when its turn comes. No change begins while a handle is held. Free of the window.

import { dragHeld } from "./editMode";

export function oneByOne<T>(begin: (asked: T) => void) {
  let busy = false;
  const waiting: T[] = [];
  /** Begins the oldest one waiting, when nothing else is under way. */
  const next = (): void => {
    if (busy || dragHeld()) return;
    const asked = waiting.shift();
    if (asked !== undefined) begin(asked);
  };
  return {
    busy: (): boolean => busy,
    /** A change is under way, until it is said to be over. */
    take: (): void => void (busy = true),
    free: (): void => void (busy = false),
    next,
    ask(asked: T): void {
      waiting.push(asked);
      next();
    },
    /** Puts all that is under way out of mind, for the tests. */
    reset(): void {
      busy = false;
      waiting.length = 0;
    },
  };
}
