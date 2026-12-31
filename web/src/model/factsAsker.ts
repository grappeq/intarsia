// The facts of a thread on the bar are asked of the core only after a pause in typing, never twice at once, and an answer is told
// with the question it answers, so that none is taken for another's. Free of the window and the core, so that it can be tried.

import { oneAtATime } from "./oneAtATime";

/** How long the typing must rest before the core is asked, ms: a drawn thread takes seconds. */
export const PAUSE = 400;

export interface Question<Q> {
  /** What the answer hangs on. */
  key: string;
  /** Who is asked about, as a step and its picked thread: an answer about another is not shown. */
  subject: string;
  ask: Q;
}

export type Answer<A> = { facts: A } | { failed: string };

export interface Told<Q, A> {
  question: Question<Q>;
  answer: Answer<A>;
}

export function createAsker<Q, A>(run: (ask: Q) => Promise<A>, tell: (told: Told<Q, A>) => void, wait = PAUSE) {
  let wanted: Question<Q> | null = null;
  let answered: string | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const calls = oneAtATime(async () => {
    const question = wanted;
    if (!question || question.key === answered) return;
    let answer: Answer<A>;
    try {
      answer = { facts: await run(question.ask) };
    } catch (error) {
      answer = { failed: error instanceof Error ? error.message : String(error) };
    }
    // Meanwhile the question went back to the one whose answer is on the screen: that one stays.
    if (wanted?.key === answered) return;
    answered = question.key;
    if (calls.awake()) tell({ question, answer });
  });
  return {
    /** The question there is now. The core is asked once it has stayed for the pause. */
    want(question: Question<Q>): void {
      calls.wake();
      wanted = question;
      clearTimeout(timer);
      if (question.key !== answered) timer = setTimeout(calls.ask, wait);
    },
    stop(): void {
      clearTimeout(timer);
      calls.rest();
    },
  };
}
