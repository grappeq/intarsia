// A way of looking at the 3D views that is on or off: one switch for all of them, kept in this browser and not in the project.

/**
 * `key`: where the browser keeps the choice. `unkept`: how it stands where nothing is kept, or the browser refuses. `storage` is
 * asked for at each use, since a browser may refuse it.
 */
export function createViewSwitch(key: string, unkept: boolean, storage: () => Pick<Storage, "getItem" | "setItem">) {
  let kept: boolean | null = null;
  const hearers = new Set<() => void>();
  const get = (): boolean => {
    if (kept === null) {
      try {
        const stored = storage().getItem(key);
        kept = unkept ? stored !== "off" : stored === "on";
      } catch {
        kept = unkept;
      }
    }
    return kept;
  };
  return {
    get,
    set(on: boolean): void {
      if (on === get()) return;
      kept = on;
      try {
        storage().setItem(key, on ? "on" : "off");
      } catch {
        // Not kept: it stands as `unkept` next time.
      }
      for (const hearer of [...hearers]) hearer();
    },
    hear(hearer: () => void): () => void {
      hearers.add(hearer);
      return () => hearers.delete(hearer);
    },
  };
}
