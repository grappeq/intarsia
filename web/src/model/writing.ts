// The parts whose shapes are being written through the core right now, for
// the whole page: the part's card and the drawing's toolbar both grey what
// waits for them. Not kept: it lasts as long as the writing does. Free of the
// window, so that it can be tested.

/** A list of parts being written, by their models' ids, that can be listened to. */
export function createWriting() {
  let now: readonly number[] = [];
  const listeners = new Set<() => void>();
  const tell = () => listeners.forEach((listener) => listener());
  return {
    /** The parts being written: the same list for as long as nothing changes. */
    looks: (): readonly number[] => now,
    hear(listener: () => void): () => void {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    has: (id: number): boolean => now.includes(id),
    /** Marks a part as being written while `work` runs, and answers with what it comes to. */
    async during<T>(id: number, work: () => Promise<T>): Promise<T> {
      now = [...now, id];
      tell();
      try {
        return await work();
      } finally {
        // Written twice at once, it is still being written until both are done.
        const at = now.indexOf(id);
        now = [...now.slice(0, at), ...now.slice(at + 1)];
        tell();
      }
    },
  };
}

/** The page's one list. */
export const writing = createWriting();
