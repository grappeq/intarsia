// What no side of the list reaches of a part, as the screen says it: rows of a table (face, where, height, area), a total line, and the
// short line for Export and the stock view. The core says where, how high and how large; no kind of face is invented. Free of the window.

import type { Unreached } from "../core/types";
import { fmt } from "../state/model";

/** One row of the table. */
export interface UnreachedRow {
  /** "Face 7" for a face of the part's file, counted from 1 as its file lists them; "Patch 2" where the part has no faces, a patch of triangles. */
  label: string;
  /** The index of the face among the part's faces, 0-based, where it is a face of the file: what a click on the row lights. */
  face?: number;
  /** The centre of what is not reached, in the drawing's frame, mm: where a click on the row looks. */
  at: [number, number];
  /** "at (62, 30)". */
  where: string;
  /** "4 to 8 mm up", or "6 mm up" where it is level, above the bottom the material first lay on. */
  height: string;
  /** "680 mm²". */
  area: string;
  mm2: number;
}

const round = (value: number, places = 1) => Math.round(value * 10 ** places) / 10 ** places;

/** An area as the page says an area, mm²: "under 1" below one, else whole. */
export function areaWords(mm2: number): string {
  return mm2 < 1 ? "under 1 mm²" : `${fmt(Math.round(mm2))} mm²`;
}

/** The rows of the table, the largest first as the core gives them. Empty where nothing is not reached, and for no answer. */
export function unreachedRows(unreached: Unreached | null | undefined): UnreachedRow[] {
  if (!unreached) return [];
  return unreached.faces.map((one, i) => ({
    label: unreached.byFaces && one.face !== undefined ? `Face ${one.face + 1}` : `Patch ${i + 1}`,
    ...(one.face !== undefined ? { face: one.face } : {}),
    at: one.at,
    where: `at (${fmt(round(one.at[0]))}, ${fmt(round(one.at[1]))})`,
    height: Math.abs(one.high - one.low) < 0.005 ? `${fmt(round(one.low, 2))} mm up` : `${fmt(round(one.low, 2))} to ${fmt(round(one.high, 2))} mm up`,
    area: areaWords(one.area),
    mm2: one.area,
  }));
}

/** What is said of the count in a list with a slant: the core does not ask from a slant what it reaches. */
export const SLANTS_NOT_COUNTED = "Slants are not counted: a face a slant reaches is in this count.";
const slantsSaid = (slants: boolean): string => (slants ? " (slants not counted)" : "");

/** "No side reaches: 2 faces, 145 mm²", or null where every side that is needed reaches everything. */
export function unreachedTotal(unreached: Unreached | null | undefined, slants = false): string | null {
  if (!unreached || unreached.faces.length === 0) return null;
  const n = unreached.faces.length;
  return `No side reaches: ${n} ${n === 1 ? "face" : "faces"}, ${areaWords(unreached.area)}${slantsSaid(slants)}`;
}

/** What follows a part's name on its line: "▲ No side reaches: 145 mm²", or null where there is nothing to say. */
export function unreachedMark(unreached: Unreached | null | undefined, slants = false): string | null {
  if (!unreached || unreached.faces.length === 0) return null;
  return `▲ No side reaches: ${areaWords(unreached.area)}${slantsSaid(slants)}`;
}

/** For the part's line in Export and the stock view: `"name" ▲ No side reaches: 145 mm²`, or null where there is nothing to say. */
export function unreachedShort(name: string, unreached: Unreached | null | undefined, slants = false): string | null {
  const mark = unreachedMark(unreached, slants);
  return mark === null ? null : `"${name}" ${mark}`;
}

/** The line once the sides the list has reach every face of the part: "Every face is reached by a side." Null where one is not reached, and for no answer. */
export function reachedAll(unreached: Unreached | null | undefined): string | null {
  return unreached && unreached.faces.length === 0 ? "Every face is reached by a side." : null;
}
