// The caliper's tick as an agent gives it: the readings alone. What they are ticked for, the jaw there now, the face and the bar, is the
// core's to say, so that none are ticked for another jaw than that. No window here.

import { core } from "../core/client";
import type { HeldOn, JawsTickedFor, Project, ToolLists } from "../core/types";
import { hasJaws } from "../state/axisJaws";
import { heldAsked } from "../state/heldCache";
import { endStartFace } from "../state/startFace";
import { coreWords } from "./axis";
import { axisStock } from "./axisStock";

type Made = ReturnType<typeof axisStock>;

/** The face the core offers a bar newly put on the axis: the usual way in where it says nothing. */
async function startsOnFor(project: Project): Promise<HeldOn> {
  if (!hasJaws(project.machine.axis)) return "tip";
  try {
    return (await core.call("jawsOnBar", heldAsked(project)))?.startsOn ?? "tip";
  } catch {
    return "tip";
  }
}

/** What readings of the jaws on the bar of `project` are ticked for, or why there is nothing to tick. */
async function ticksFor(project: Project): Promise<{ tickedFor: JawsTickedFor } | { refused: string }> {
  try {
    const jaws = await core.call("jawsOnBar", heldAsked(project));
    if (!jaws) return { refused: "The machine's settings say the chuck has no jaws: there is nothing a caliper is to check." };
    return jaws.tickedFor ? { tickedFor: jaws.tickedFor } : { refused: `The chuck's jaws have no ${jaws.heldOn} step: say which of them holds the bar first.` };
  } catch (e) {
    return { refused: coreWords(e instanceof Error ? e.message : String(e)) };
  }
}

/**
 * What stock_set's input makes of a project (`axisStock`), its readings ticked for the bar it makes of `project`; or why it makes nothing
 * of `project`. Should another change come between, the tick is for what was asked of, and the core does not count it.
 */
export async function stockTicked(project: Project, input: Record<string, any>, lists: () => ToolLists): Promise<{ make: (p: Project) => Made } | { refused: string }> {
  let asked = axisStock(project, input, lists());
  if ("refused" in asked) return asked;
  if (input.heldOn !== undefined) endStartFace(project.id);
  // Newly on the axis with no face named, the bar starts on the face the page would start it on.
  if (project.base.held !== "axis" && asked.project.base.held === "axis" && input.heldOn === undefined) {
    const startsOn = await startsOnFor(asked.project);
    if (startsOn !== "tip") {
      input = { ...input, heldOn: startsOn };
      asked = axisStock(project, input, lists());
      if ("refused" in asked) return asked;
    }
  }
  const given = input;
  if (!given.jawsChecked) return { make: (p) => axisStock(p, given, lists()) };
  const ticks = await ticksFor(asked.project);
  return "refused" in ticks ? ticks : { make: (p) => axisStock(p, given, lists(), ticks.tickedFor) };
}
