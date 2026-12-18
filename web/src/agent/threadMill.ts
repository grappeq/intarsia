// The thread mill of a thread step an agent changes the width or pitch of: chosen as the page's own panel chooses it
// (withThreadPicked), unless the same call names a tool. The typed hole is kept, as before; only the tool is taken.

import type { Step, Tool } from "../core/types";
import { threadName, withThreadPicked } from "../model/threads";

const same = (a: number, b: number) => Math.abs(a - b) < 1e-6;

/** The step after step_update with its mill chosen where it should be, and a short sentence on what became of the mill. */
export function withThreadMillPicked(was: Step, updated: Step, taskInput: Record<string, unknown> | undefined, tools: Tool[]): { step: Step; mill?: string } {
  const before = was.task;
  const after = updated.task;
  if (before.type !== "thread" || after.type !== "thread") return { step: updated };
  const named = taskInput?.diameter !== undefined || taskInput?.pitch !== undefined;
  if (!named || (same(before.diameter, after.diameter) && same(before.pitch, after.pitch)) || taskInput?.toolId !== undefined) return { step: updated };
  // The tool as it was before the call, not as the call left it.
  const picked = withThreadPicked({ toolId: before.toolId }, tools, after.diameter, after.pitch);
  const toolId = picked.toolId ?? before.toolId;
  const thread = threadName(after.diameter, after.pitch);
  const tool = tools.find((t) => t.id === toolId);
  const step = { ...updated, task: { ...after, toolId } } as Step;
  // Each sentence says only what is so: sold for the thread, of its pitch, the only one, or neither.
  const none = `none in the list is sold for ${thread}`;
  const hasPitch = tool?.pitch !== undefined && same(tool.pitch, after.pitch);
  const sold = hasPitch && tool?.threadDiameter !== undefined && same(tool.threadDiameter, after.diameter);
  // No tool, or the id of one no longer in the list.
  if (!tool) return { step, mill: `No mill chosen: ${none}. Name one as task.toolId.` };
  if (toolId !== before.toolId) return { step, mill: sold ? `Mill changed to "${tool.name}", sold for ${thread}.` : `Mill changed to "${tool.name}", the only thread mill in the list: ${none}.` };
  if (sold) return { step, mill: `Mill kept: "${tool.name}" is sold for ${thread}.` };
  if (hasPitch) return { step, mill: `Mill kept: "${tool.name}" has the thread's pitch.` };
  return { step, mill: `Mill kept: "${tool.name}", as ${none}. Name another as task.toolId if it does not suit.` };
}
