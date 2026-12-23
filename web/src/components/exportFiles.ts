// What Export says of the files still to be made. A list worked out before the project changed is not asked for files any more
// (`ExportList`), so what has none then is not waited for: it says there is none, and what brings it. Free of the window.

/** A file the ticks come to: what has been made of it, or why it cannot be. */
export interface Asked {
  built: unknown;
  errors: readonly string[];
}

const unmade = (out: Asked): boolean => out.built === null && out.errors.length === 0;

/** Whether files are being made: never of a list that is out of date, whose missing files nothing is making. */
export const filesAwaited = (outs: readonly Asked[], stale: boolean): boolean => !stale && outs.some(unmade);

/** A file's card where it has no name yet. */
export const unnamedFile = (out: Asked, stale: boolean): string => (out.errors.length > 0 || stale ? "No file" : "Making the file…");

/** Said by the Download button of a list out of date that lacks a file; null otherwise. */
export const staleLine = (outs: readonly Asked[], stale: boolean): string | null => (stale && outs.some(unmade) ? "Work it out again to make the files." : null);
