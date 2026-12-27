// A project written before version 32 counted a bar's length from its end inside the chuck. The core makes it the new one as it reads
// it, so the page says so once, as it opens: saved again it is version 32. Free of the window.

import type { Project } from "../core/types";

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

const marked = new WeakSet<Project>();

/** The project read from `text`, marked where the page is to say its bar was recounted as it opens. */
export function readFrom(text: string, project: Project): Project {
  if (recountedFrom(text)) marked.add(project);
  return project;
}

export const isRecounted = (project: Project): boolean => marked.has(project);
