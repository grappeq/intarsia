// stock_render looking from a face of the material: the stock after some steps of the list as the core keeps it for that face, on that
// face's own grid and thickness, for an edge cut standing on it. Asked of the timeline last worked out for this very project.

import { core } from "../core/client";
import type { Face, Project, StockTimeline } from "../core/types";
import { FACES, FACE_WORDS } from "../model/lie";
import { stockColor } from "../state/model";
import { reliefPng } from "./render";

const r3 = (n: number) => Math.round(n * 1000) / 1000;

/** The faces a view can be asked of, in words for the schema. */
export const SEEN_FROM_FACES: readonly Face[] = FACES;

/**
 * The picture of the stock seen from `face` after `at` steps: the answer, or in `why` what is in the way. `project` is the one the
 * timeline was made for. The face is seen as the core keeps it: with it up, seen from above; a face not up as it stood at the last turn.
 */
export async function seenFromSaid(
  result: StockTimeline,
  project: Project,
  lists: Parameters<typeof stockColor>[1],
  at: number,
  width: number,
  face: Face,
): Promise<{ why: string } | { said: Record<string, unknown> }> {
  const given = await core.call("seenFrom", project, at, face);
  if (!given) {
    return { why: `There is no view of ${FACE_WORDS[face]} after ${at === 0 ? "none of the steps" : `${at} step${at === 1 ? "" : "s"}`}: no step has cut standing on it by then, or the stock was not worked out for this project (call timeline_build first).` };
  }
  const { seen, heights } = given;
  const picture = reliefPng({ nx: seen.nx, ny: seen.ny, cell: seen.cell, heights, colors: [stockColor(project, lists)], thickness: seen.thickness }, width);
  const last = at === 0 ? undefined : project.steps.find((j) => j.id === result.steps[at - 1].stepId);
  return {
    said: {
      what: `the stock seen from ${FACE_WORDS[face]} after ${at === 0 ? "none of the steps" : `"${last?.name ?? at}"`}`,
      seenFrom: face,
      from: seen.from,
      at,
      of: result.steps.length,
      thickness: r3(seen.thickness),
      note:
        seen.from === "above"
          ? "The face is seen from above, as it lies when it is up: the cuts made standing on it."
          : "The face is not up here: it is shown as it stood at the last turn, seen from below.",
      deepest: r3(-picture.lowest),
      ...(picture.through ? { cutThrough: true } : {}),
      images: [{ mimeType: "image/png", data: picture.data, label: `Seen from ${FACE_WORDS[face]}, as simulated; darker where it is cut further, clear where it is open right through.` }],
    },
  };
}
