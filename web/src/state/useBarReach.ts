// The core's answer for how deep the shown bit reaches along the project's bar, asked again when anything it reads changes. An answer
// is given only for the very question it was asked for.

import { useEffect, useState, useSyncExternalStore } from "react";
import { core } from "../core/client";
import type { BarReach, Project, ReachAsk } from "../core/types";
import { bitVersion, hearBit, reachKey } from "./reachBit";

/** The one way the page asks the core how deep a bit reaches: for the bar's picture and for the bands over the drawing. */
export const askBar = (project: Project, ask: ReachAsk) => core.call("reachOnBar", project, ask);

/** Draws the caller anew when the step or the bit the reach is shown for changes. */
export const useBitKept = (): number => useSyncExternalStore(hearBit, bitVersion, bitVersion);

export interface ReachAnswer {
  reach: BarReach | null;
  /** Why the core would not answer. */
  error: string | null;
}

/** Null on the bed, with no bit, and until the question is answered. */
export function useBarReach(project: Project, ask: ReachAsk | null): ReachAnswer | null {
  const key = ask && project.base.held === "axis" ? reachKey(project, ask) : null;
  const [said, setSaid] = useState<{ key: string; answer: ReachAnswer } | null>(null);
  useEffect(() => {
    if (key === null || !ask) return;
    let gone = false;
    askBar(project, ask).then(
      (reach) => !gone && setSaid({ key, answer: { reach, error: null } }),
      (e: unknown) => !gone && setSaid({ key, answer: { reach: null, error: e instanceof Error ? e.message : String(e) } }),
    );
    return () => {
      gone = true;
    };
    // Only what the question reads is watched: it is in the key.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return key !== null && said?.key === key ? said.answer : null;
}
