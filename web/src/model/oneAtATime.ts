// A call to the core that is never run twice at once and never cut short: asked for while one is running, it waits for that one to
// finish and is then run once, however often it was asked for, so that it finds the newest state. Free of the window and the core,
// so that it can be tested.

/**
 * A call asked for with `ask`. `rest` while the component that asks is down: nothing is begun then; `wake` when it is up, also when
 * the same one is put up again, as React does with every component while the app is developed.
 */
export interface Asking {
  ask: () => void;
  rest: () => void;
  wake: () => void;
  /** Whether it is awake: an answer that comes while it rests is for nobody. */
  awake: () => boolean;
}

/** What asks; `run` reads whatever it needs of the state as it is when it starts, and settles when its answer is dealt with. */
export function oneAtATime(run: () => Promise<void>): Asking {
  let running = false;
  let again = false;
  let up = true;
  const go = (): void => {
    if (!up) return;
    if (running) {
      again = true;
      return;
    }
    running = true;
    again = false;
    run()
      .catch(() => undefined)
      .finally(() => {
        running = false;
        if (again) go();
      });
  };
  return {
    ask: go,
    rest: () => {
      up = false;
      again = false;
    },
    wake: () => void (up = true),
    awake: () => up,
  };
}

/** Whether every part of a state is the very one it was asked for: the project's parts that the wood hangs on. */
export const samePartsAs = (asked: readonly unknown[], now: readonly unknown[]): boolean => asked.length === now.length && asked.every((part, i) => part === now[i]);
