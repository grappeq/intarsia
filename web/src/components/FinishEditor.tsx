// "The cut" of a step that finishes to the model: the ridge its ball end mill leaves or the stepover that leaves it, which way
// the passes run, and whether flat floors and upright walls are gone over too. The sums are the core's.

import { useEffect, useState } from "react";
import { core } from "../core/client";
import type { FinishOp, Tool } from "../core/types";
import { ballOf, stepoverTyping } from "../model/finish";
import { resolveTool } from "../state/model";
import { useApp, useDispatch } from "../state/store";
import { FinishFields } from "./FinishFields";

/** The stepover whose ridges are `ridge` high, by the core; undefined with no ball, and until it has answered. */
function useStepover(ball: Tool | undefined, ridge: number): number | undefined {
  const asked = ball ? JSON.stringify([ball, ridge]) : null;
  const [known, setKnown] = useState<{ asked: string; stepover: number | null } | null>(null);
  useEffect(() => {
    if (asked === null) return;
    let current = true;
    const [tool, height] = JSON.parse(asked) as [Tool, number];
    core.call("stepoverForScallop", tool, height).then(
      (stepover) => current && setKnown({ asked, stepover }),
      () => current && setKnown({ asked, stepover: null }),
    );
    return () => {
      current = false;
    };
  }, [asked]);
  return known && known.asked === asked ? (known.stepover ?? undefined) : undefined;
}

export function FinishEditor({ stepId, task }: { stepId: string; task: FinishOp }) {
  const { tools, project } = useApp();
  const dispatch = useDispatch();
  const ball = ballOf(resolveTool(task.toolId, tools, project));
  const stepover = useStepover(ball, task.ridge);
  const change = (next: Partial<FinishOp>) => dispatch({ type: "updateStep", id: stepId, update: (j) => (j.task.type === "finish" ? { ...j, task: { ...j.task, ...next } } : j) });
  const [typing] = useState(() => stepoverTyping((tool, typed) => core.call("scallopHeight", tool, typed)));
  const typeStepover = (typed: number) => {
    if (!ball) return;
    // Onto the step as it is by then: the core answers a moment later.
    void typing(ball, task, typed, (ridged) => dispatch({ type: "updateStep", id: stepId, update: (j) => (j.task.type === "finish" ? { ...j, task: ridged(j.task) } : j) }));
  };
  return <FinishFields task={task} ball={ball} stepover={stepover} onChange={change} onStepover={typeStepover} />;
}
