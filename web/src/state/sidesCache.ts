// What the core said of the sides of a list of steps, kept once for everyone who asks for the same list, and the rule for which
// answer may be shown. Free of the window and of the core, so that it can be tried: the call itself is handed in.

import type { StepSide } from "../core/types";

export const NO_SIDES: StepSide[] = [];

/** How many answers are kept: a few, for the lists a page asks about at once (the open project, the one its files were made from). */
const KEPT = 8;

export class SidesCache {
  private answers = new Map<string, StepSide[]>();
  /** By project: the answer of the newest question that has been answered, and which question that was. */
  private latest = new Map<string, { seq: number; sides: StepSide[] }>();
  private asked = new Set<string>();
  private seq = 0;
  private listeners = new Set<() => void>();

  private static id(scope: string, key: string): string {
    return `${scope}\u0000${key}`;
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  private changed() {
    this.listeners.forEach((l) => l());
  }

  /**
   * What may be shown for the list `key` of project `scope`: its own answer; else, while it is out, the answer to an earlier list
   * of the same project (so that headings do not blink); never an answer of another project; nothing for a list that needs none.
   */
  peek(scope: string, key: string): StepSide[] {
    if (key === "") return NO_SIDES;
    return this.answers.get(SidesCache.id(scope, key)) ?? this.latest.get(scope)?.sides ?? NO_SIDES;
  }

  /**
   * Ask for the list `key` of project `scope`, once: a second ask for the same list, while it is out or after it is answered, makes
   * no call. A failed call is kept as an answer of no sides, so that nothing wrong is shown.
   */
  ask(scope: string, key: string, call: () => Promise<StepSide[]>): void {
    if (key === "") return;
    const id = SidesCache.id(scope, key);
    if (this.asked.has(id)) return;
    this.asked.add(id);
    const seq = ++this.seq;
    const put = (sides: StepSide[]) => {
      this.answers.set(id, sides);
      // A late answer to an older question does not replace the answer to a newer one.
      if (seq > (this.latest.get(scope)?.seq ?? 0)) this.latest.set(scope, { seq, sides });
      while (this.answers.size > KEPT) {
        const oldest = this.answers.keys().next().value as string;
        this.answers.delete(oldest);
        this.asked.delete(oldest);
      }
      this.changed();
    };
    let out: Promise<StepSide[]>;
    try {
      out = call();
    } catch {
      put(NO_SIDES);
      return;
    }
    out.then(put, () => put(NO_SIDES));
  }
}

/** The one cache the page shares. */
export const sidesCache = new SidesCache();
