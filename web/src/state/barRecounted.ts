// What the core changes as it reads an older project with a bar on the 4th axis, which the page says once, as it opens: saved again the
// file is of this version. Before version 32 a bar's length counted from its end inside the chuck; before version 35 a lathe profile
// cut a neck at a held far end. Read from the file's own text, before the core makes it new. Free of the window.

import type { Project } from "../core/types";
import { NECK_GONE, RECOUNTED } from "./barWords";
import { neckGoneFrom } from "./neckGone";

/** The first version whose bar counts its length between the jaws. */
const COUNTED_BETWEEN = 32;

/** Whether the file `text` is of an older version and has a bar on the 4th axis in it. False for anything that is no project file. */
export function recountedFrom(text: string): boolean {
  try {
    const file = JSON.parse(text) as { formatVersion?: unknown; project?: { base?: { held?: unknown } } };
    return typeof file.formatVersion === "number" && file.formatVersion < COUNTED_BETWEEN && file.project?.base?.held === "axis";
  } catch {
    return false;
  }
}

/** What is said once of the file `text` as it opens, else "". */
export const openedSaidOf = (text: string): string => [recountedFrom(text) ? RECOUNTED : "", neckGoneFrom(text) ? NECK_GONE : ""].filter(Boolean).join(" ");

const marked = new WeakMap<Project, string>();

/** The project read from `text`, marked with what the page is to say of it as it opens. */
export function readFrom(text: string, project: Project): Project {
  const said = openedSaidOf(text);
  if (said) marked.set(project, said);
  return project;
}

/** What is to be said of a project as it opens, else null. */
export const openedSaid = (project: Project): string | null => marked.get(project) ?? null;

/** What an agent is told of the file `text` as it opens it: nothing where there is nothing to say. */
export function openedNote(text: string): { openedNote?: string } {
  const said = openedSaidOf(text);
  return said ? { openedNote: said } : {};
}

/** What the page says when the open project is shown again as it was saved elsewhere, and after it what is said of that file as it opens. */
export const savedElsewhereSaid = (project: Project): string => ["This project was saved from another window or browser. It is shown as it was saved there.", openedSaid(project)].filter(Boolean).join(" ");
