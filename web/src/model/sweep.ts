// Taking away, when the app starts, the models nothing uses any more. Free
// of the window and the storage, which it is given, so that it can be tested.

import type { Project } from "../core/types";
import { modelsOf } from "../storage/modelFile";

/** How long a model nothing uses is left, ms: a day. One kept a moment ago may be on its way into a project, in this tab or another. */
export const SWEEP_AFTER = 24 * 60 * 60 * 1000;

/** Takes away the models no kept project names, but for those in `keep` and those kept since `before`. Gives those taken away. */
export type Sweep = (keep: string[], before: number) => Promise<string[]>;

/** What the sweep goes by when the app starts. */
export interface AtStart {
  /**
   * True when this browser is the only place the page keeps projects in: no server, and no folder chosen or known. Projects kept in
   * a folder or on a server have their models in this browser all the same, and the browser's database does not know of them: where
   * there may be such, nothing is swept in the browser.
   */
  onlyHere: boolean;
  /** The place in use. Missing: the browser. */
  place?: "browser" | "folder" | "server";
  /** The project that is open. It may not be kept yet. */
  open: Pick<Project, "design">;
  /** Now, milliseconds since 1970. */
  now: number;
}

/**
 * Sweeps the models that no kept project uses, nor the open one, and that were kept more than a day ago. With a folder or a server
 * in use, that place is swept, with `sweepPlace`, and the browser's store is left as it is; with the browser in use, the browser's
 * store is swept with `sweep`, and only where it is the one place. Each sweep is the storage's: it is told what to keep and from
 * when on to leave alone. Gives the fingerprints of the models taken away.
 */
export async function sweepAtStart(start: AtStart, sweep: Sweep, sweepPlace?: Sweep): Promise<string[]> {
  const keep = modelsOf(start.open);
  const before = start.now - SWEEP_AFTER;
  if (start.place === "folder" || start.place === "server") return sweepPlace ? sweepPlace(keep, before) : [];
  if (!start.onlyHere) return [];
  return sweep(keep, before);
}
