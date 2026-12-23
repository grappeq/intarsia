// The "!" on the line of a step that waits, and its small text: its shapes are of a side that is not the one it stands on. The
// sentence is in the mark's title and in the step's own detail.

import { useSyncExternalStore } from "react";
import type { Step } from "../core/types";
import { angleNews } from "../model/angleShapes";
import { waitingOf } from "../model/undersideWaits";
import { useApp } from "../state/store";
import { useStepSides } from "../state/useStepSides";

/** What a step's line says in place of its summary while it waits, or null. Reads the sides, so that it is drawn again when they come. */
export function useStepWaiting(step: Step) {
  const { project } = useApp();
  useStepSides();
  useSyncExternalStore(angleNews.subscribe, angleNews.version);
  return waitingOf(project, step);
}

/** The "!" mark of a waiting step's line. */
export function WaitingMark({ detail }: { detail: string }) {
  return (
    <span className="mark warn waiting" title={detail} aria-label={detail}>
      !
    </span>
  );
}

/** A warning in a waiting step's own detail. */
export function WaitingNote({ step }: { step: Step }) {
  const waiting = useStepWaiting(step);
  return waiting ? (
    <p className="callout warn" role="status">
      {waiting.detail}
    </p>
  ) : null;
}

/** The small text of a step's line: its summary, or while it waits, why, with the "!" at the right end of the line. */
export function StepLineText({ step, summary }: { step: Step; summary: string }) {
  const waiting = useStepWaiting(step);
  return (
    <span className="job-line">
      <span className="muted">{waiting ? waiting.line : summary}</span>
      {waiting && <WaitingMark detail={waiting.detail} />}
    </span>
  );
}
