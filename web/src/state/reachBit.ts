// Which step and bit the reach is shown for, in the bar's side picture and over the drawing alike, and what is asked of the core for it.
// The step last open and the bit picked are kept here, for the page's run and not in the file. Free of the window.

import type { Project, ReachAsk, Tool } from "../core/types";
import { barAngle } from "./axisTurn";
import { heldKey } from "./heldCache";
import { resolveTool, stepToolIds } from "./model";

/** By project id: the step last open, and the bit picked (`null`: none). */
const seen = new Map<string, { step: string | null; picked?: string | null }>();
const hearers = new Set<() => void>();
let version = 0;

function keep(projectId: string, kept: { step: string | null; picked?: string | null }): void {
  const before = seen.get(projectId);
  if (before && before.step === kept.step && before.picked === kept.picked) return;
  seen.set(projectId, kept);
  version++;
  for (const hearer of [...hearers]) hearer();
}

export function hearBit(hearer: () => void): () => void {
  hearers.add(hearer);
  return () => hearers.delete(hearer);
}

/** A number that changes when the step or the bit kept does. */
export const bitVersion = (): number => version;

/** A step was opened. A bit picked stays where it is one of the step's `own`; else the step's first tool is the bit again. */
export function noteStepOpen(projectId: string, stepId: string, own: readonly string[] = []): void {
  const picked = seen.get(projectId)?.picked;
  keep(projectId, picked && own.includes(picked) ? { step: stepId, picked } : { step: stepId });
}

export function pickBit(projectId: string, toolId: string | null): void {
  keep(projectId, { step: seen.get(projectId)?.step ?? null, picked: toolId });
}

export const lastStepOpen = (projectId: string): string | null => seen.get(projectId)?.step ?? null;

/** The bit picked by hand since it was last put back; null where none is. */
export const pickedBit = (projectId: string): string | null => seen.get(projectId)?.picked ?? null;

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
export function reachAsk(project: Project, tool: Tool, at: number, own: Pick<ReachAsk, "angle" | "stickOut" | "spots" | "holesOf"> = {}): ReachAsk {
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
    ...(own.holesOf !== undefined ? { holesOf: own.holesOf } : {}),
  };
}

/** Which step and which lying the bar's picture counts the reach for: the step at `at` (-1: none). */
export function countedFor(project: Project, at: number): string {
  const step = project.steps[at];
  return step ? `For ${step.name}, the bar at ${barAngle(project.steps, at)}°.` : "For no step, the bar at 0°.";
}

/** A text that changes when the answer may: the bar, the jaws and their tick, the face, the machine, the tool and the step's own numbers. */
export function reachKey(project: Project, ask: ReachAsk): string {
  return JSON.stringify([project.id, heldKey(project), project.machine, project.setup.safeHeight, ask]);
}
