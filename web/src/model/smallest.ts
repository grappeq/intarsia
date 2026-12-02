// The smallest difference from a part that the check says, a setting of the project (`check.smallest`): 0.05 mm unless the
// project says otherwise, and left out of the project while it is that, as the core writes it. Free of the window.

import coreValues from "../core/core-values.json";
import type { Project } from "../core/types";

/** What the core takes when the project says nothing, mm. */
export const SMALLEST_SAID = coreValues.check.smallest.default;
/** The least and the most the core takes, mm: it refuses a number outside. */
export const SMALLEST_SAID_RANGE = coreValues.check.smallest.range as [number, number];

/** Whether a number is one the core takes. */
export function usableSmallest(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value) && value >= SMALLEST_SAID_RANGE[0] && value <= SMALLEST_SAID_RANGE[1];
}

/** The smallest difference the project has said, mm: its own where it has a usable one, else the usual. */
export function smallestSaid(project: Pick<Project, "check">): number {
  const own = project.check?.smallest;
  return usableSmallest(own) ? own : SMALLEST_SAID;
}

/**
 * The project with that smallest difference said. The usual one is left out of the file, and a `check` with nothing left in it
 * goes too; a number the core would refuse changes nothing. The same project back where nothing changes.
 */
export function withSmallestSaid(project: Project, value: number): Project {
  if (!usableSmallest(value)) return project;
  const { check, ...rest } = project;
  // What was there that is no number the core takes, and an empty `check`, go with the change; the usual is not written.
  const { smallest: _was, ...others } = check ?? {};
  const next: NonNullable<Project["check"]> = value === SMALLEST_SAID ? others : { ...others, smallest: value };
  const keys = Object.keys(next);
  const same = keys.length === 0 ? check === undefined : check !== undefined && keys.length === Object.keys(check).length && keys.every((k) => (check as Record<string, unknown>)[k] === (next as Record<string, unknown>)[k]);
  if (same) return project;
  return keys.length > 0 ? { ...rest, check: next } : rest;
}
