// Which bit's reach the bar's picture shows, and what is asked of the core for it. The bar's panel is up only while no step is open, so
// the step last open is kept here, for the page's run and not in the file. Free of the window.

import type { Project, ReachAsk, Tool } from "../core/types";
import { barAngle } from "./axisTurn";
import { heldKey } from "./heldCache";
import { resolveTool, stepToolIds } from "./model";

/** By project id: the step last open, and the bit picked since then (`null`: none). */
const seen = new Map<string, { step: string | null; picked?: string | null }>();

/** A step was opened: its tool is the bit again. */
export function noteStepOpen(projectId: string, stepId: string): void {
  seen.set(projectId, { step: stepId });
}

export function pickBit(projectId: string, toolId: string | null): void {
  seen.set(projectId, { step: seen.get(projectId)?.step ?? null, picked: toolId });
}

export interface Bit {
  toolId: string | null;
  /** Where the step last open stands in the list; -1 where none is. */
  at: number;
}

/** The bit shown: the one picked, else the first tool of the step last open, else none. */
export function bitShown(project: Project, tools: Tool[]): Bit {
  const kept = seen.get(project.id);
  const at = project.steps.findIndex((step) => step.id === kept?.step);
  const own = at < 0 ? null : (stepToolIds(project.steps[at])[0] ?? null);
  const toolId = kept?.picked !== undefined ? kept.picked : own;
  return { toolId: resolveTool(toolId, tools, project) ? toolId : null, at };
}

/** What `reachOnBar` is asked for a tool, with the angle, the safe height and the pass of the step at `at` (-1: of no step). */
export function reachAsk(project: Project, tool: Tool, at: number, own: Pick<ReachAsk, "angle" | "stickOut" | "spots"> = {}): ReachAsk {
  const step = project.steps[at];
  // Only a step's own number: the core finds the tool's row itself.
  const pass = step?.cutOverrides?.[tool.id]?.stepdown;
  return {
    tool,
    angle: own.angle ?? (step ? barAngle(project.steps, at) : 0),
    ...(own.stickOut !== undefined ? { stickOut: own.stickOut } : {}),
    ...(step?.setup ? { safeHeight: step.setup.safeHeight } : {}),
    ...(pass !== undefined ? { pass } : {}),
    ...(own.spots ? { spots: own.spots } : {}),
  };
}

/** A text that changes when the answer may: the bar, the jaws and their tick, the face, the machine, the tool and the step's own numbers. */
export function reachKey(project: Project, ask: ReachAsk): string {
  return JSON.stringify([project.id, heldKey(project), project.machine, project.setup.safeHeight, ask]);
}
