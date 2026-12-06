// The parts whose shapes are being written through the core right now, for
// the whole page: the part's row in the layers says so, and the drawing's
// toolbar greys what waits for them. Not kept: it lasts as long as the
// writing does. Free of the window, so that it can be tested.

/**
 * What a part is known by in the list: its project and its model's id, since a model's ids begin again in every project, and a
 * write goes on when another project is opened.
 */
export const writingKey = (project: string, model: number): string => `${project}:${model}`;

/** A list of parts being written, by `writingKey`, that can be listened to. */
export function createWriting() {
  let now: readonly string[] = [];
  const listeners = new Set<() => void>();
  const tell = () => listeners.forEach((listener) => listener());
  return {
    /** The parts being written: the same list for as long as nothing changes. */
    looks: (): readonly string[] => now,
    hear(listener: () => void): () => void {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    has: (key: string): boolean => now.includes(key),
    /** Marks a part, by `writingKey`, as being written while `work` runs, and answers with what it comes to. */
    async during<T>(id: string, work: () => Promise<T>): Promise<T> {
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
