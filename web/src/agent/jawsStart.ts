// The face of the chucks' jaws that stock_set puts a bar newly on the axis on: the core's offer. No window here.

import { core } from "../core/client";
import type { HeldOn, Project, ToolLists } from "../core/types";
import { hasJaws } from "../state/axisJaws";
import { heldAsked } from "../state/heldCache";
import { endStartFace } from "../state/startFace";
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

/** What stock_set's input makes of a project (`axisStock`), with the face a bar newly on the axis starts on; or why it makes nothing of `project`. */
export async function stockWithStartFace(project: Project, input: Record<string, any>, lists: () => ToolLists): Promise<{ make: (p: Project) => Made } | { refused: string }> {
  const asked = axisStock(project, input, lists());
  if ("refused" in asked) return asked;
  if (input.heldOn !== undefined) endStartFace(project.id);
  let given = input;
  // Newly on the axis with no face named, the bar starts on the face the page would start it on.
  if (project.base.held !== "axis" && asked.project.base.held === "axis" && input.heldOn === undefined) {
    const startsOn = await startsOnFor(asked.project);
    if (startsOn !== "tip") {
      given = { ...input, heldOn: startsOn };
      const faced = axisStock(project, given, lists());
      if ("refused" in faced) return faced;
    }
  }
  return { make: (p) => axisStock(p, given, lists()) };
}
