// What an answer says of one placed part beside its place and size: how the core says it sits, and what was found of it that is no
// shape. Both leave out what is not true of a part turned all over its length, as its row in the layers does (model/partRow.ts):
// only by a stock worked out for the project as it is (`timeline`).

import { core } from "../core/client";
import type { PlacedModel, Project } from "../core/types";
import { featureNotes } from "../model/live";
import { notesTurnedWhole } from "../model/notes";
import { wholeTurned } from "../model/turnedParts";
import type { Timeline } from "../state/store";

type Listed = Pick<Timeline, "project" | "result"> | null;

const r3 = (n: number) => Math.round(n * 1000) / 1000;

/** What the core says of how one part sits in the stock, or nothing when it cannot say. */
export async function modelNotes(project: Project, id: number, timeline: Listed): Promise<string[]> {
  try {
    const model = project.design?.models?.find((m) => m.id === id);
    const round = !!model && wholeTurned(timeline, project, model);
    return (await core.call("modelChecks", project)).filter((check) => check.model === id && !(round && check.kind === "lifted")).map((check) => check.text);
  } catch {
    return [];
  }
}

/**
 * What the core found of a part that is no shape of it, as `found`, where it is at hand: a round hole it cannot reach, and the like;
 * and as `unreached` the area of its faces not reached from above, mm², where the core said it.
 */
export function foundOf(model: PlacedModel, project: Project, timeline: Listed): { found?: string[]; unreached?: number } {
  const noted = featureNotes.get(model);
  if (!noted) return {};
  // Of a part turned all over its length no face is out of reach for lying underneath.
  const round = wholeTurned(timeline, project, model);
  const notes = round ? notesTurnedWhole(noted.notes) : noted.notes;
  return { ...(notes.length > 0 ? { found: notes } : {}), ...(noted.unreached !== undefined && !round ? { unreached: r3(noted.unreached) } : {}) };
}
