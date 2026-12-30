// The row of a Facing's cut into a part, as the card says it for the list and for one side of it: a fault, though a Facing is tied to
// nothing, since no Facing is meant to cut a part. Free of the window.

import type { Found, Project } from "../core/types";
import { placeOf, type CardLine, type Go } from "./partCard";

export function isFacing(project: Project, stepId: string): boolean {
  return project.steps.find((s) => s.id === stepId)?.task.type === "facing";
}

/**
 * `much` and `where` are the depth and the place as the rows beside this one say them. `side` is given for a side's row: its number,
 * what the row starts with and the core's name for it.
 */
export function facedRow(
  faced: Found & { stepId: string },
  say: { names: ReadonlyMap<string, string>; quoted: (name: string, short?: boolean) => string; toStep: (stepId: string) => Go | undefined },
  much: string,
  where: string,
  side?: { side: number; label: string; sideName: string },
): CardLine {
  const name = say.names.get(faced.stepId);
  const from = side ? ` cut from ${side.sideName},` : "";
  const who = name !== undefined ? `${say.quoted(name, false)}, a Facing${side ? from : ","}` : `A facing${from}`;
  return {
    key: side ? `side${side.side}-faced` : "faced",
    tone: "check",
    text: `${side ? `${side.label} · ` : ""}Cut into by ${name !== undefined ? say.quoted(name) : "a facing"}: up to ${much}`,
    place: placeOf(where),
    figures: { step: name !== undefined ? say.quoted(name, false) : undefined, by: "facing", amount: much },
    title: `${who} took ${much} out of the part${where}. The picture after that step shows it. The file is still given.`,
    go: say.toStep(faced.stepId),
  };
}
