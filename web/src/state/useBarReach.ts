// The core's answer for how deep the shown bit reaches along the project's bar, asked again when anything it reads changes. An answer
// is given only for the very question it was asked for.

import { useEffect, useState } from "react";
import { core } from "../core/client";
import type { BarReach, Project, ReachAsk } from "../core/types";
import { reachKey } from "./reachBit";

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
    core.call("reachOnBar", project, ask).then(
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
