// What the core changes as it reads an older project with a bar on the 4th axis, which the page says once, as it opens: saved again the
// file is of this version. Before version 32 a bar's length counted from its end inside the chuck; before version 35 a lathe profile
// cut a neck at a held far end. Read from the file's own text, before the core makes it new. Free of the window.

import type { Project } from "../core/types";
import { NECK_GONE, RECOUNTED } from "./barWords";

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

/** The first version whose lathe profile cuts no neck. */
const NO_NECK = 35;

type OldBase = { held?: unknown; farEnd?: unknown; tailstock?: unknown; inFarChuck?: unknown };
type OldStep = { task?: { type?: unknown; faces?: unknown } };

/** Whether something held the bar's far end: as version 32 says it, or before. */
const wasHeld = (base: OldBase): boolean => (base.farEnd ?? null) !== null || base.tailstock === true || (base.inFarChuck ?? null) !== null;

/** Whether the file `text` is of an older version and a lathe profile of it, all round, cut a neck at a held far end. */
export function neckGoneFrom(text: string): boolean {
  try {
    const file = JSON.parse(text) as { formatVersion?: unknown; project?: { base?: OldBase; steps?: OldStep[] } };
    const { base, steps } = file.project ?? {};
    if (typeof file.formatVersion !== "number" || file.formatVersion >= NO_NECK || base?.held !== "axis" || !wasHeld(base)) return false;
    return (steps ?? []).some((step) => step.task?.type === "lathe" && (step.task.faces ?? null) === null);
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
