// Everything the panel of a thread on the bar works with: the lists of its part, its cutter and the core's facts. Nothing for any
// other step. The facts are asked once for both halves of the panel.

import type { GrooveList, Peg, Step, Tool } from "../core/types";
import { resolveTool } from "../state/model";
import { useApp } from "../state/store";
import { useBarFacts, usePegs, type StepFacts } from "./useBarThread";
import { useGrooveLists } from "./useGrooveLists";

export interface BarView {
  list: GrooveList | null;
  pegs: Peg[];
  /** Whether both lists have answered. */
  known: boolean;
  /** Why the core would not have the part. */
  refused: string | null;
  tool: Tool | undefined;
  facts: StepFacts;
}

export function useBarView(step: Step): BarView {
  const { project, tools } = useApp();
  const task = step.task.type === "bar_thread" ? step.task : null;
  const model = task ? project.design?.models?.find((m) => m.id === task.model) : undefined;
  const grooves = useGrooveLists(project, model ? [model] : []);
  const said = model ? grooves.of(model) : undefined;
  const pegs = usePegs(project, model);
  const facts = useBarFacts(project, model, step.id, task?.drawn);
  const refused = [said, pegs].flatMap((one) => (one && "refused" in one ? [one.refused] : []))[0] ?? null;
  return {
    list: said && "list" in said ? said.list : null,
    pegs: pegs && "list" in pegs ? pegs.list.pegs : [],
    known: !!said && !!pegs,
    refused,
    tool: task ? resolveTool(task.toolId, tools, project) : undefined,
    facts,
  };
}
