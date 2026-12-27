// Which face of the jaws a bar newly put on the axis in the page starts on. The core offers one by the bar's size (`startsOn`), which is
// often typed only after the material is held, so the offer is followed while the user has not said a face themself: not tapped one,
// and no one else changed it. Kept for this session of the page alone: a bar of a project opened anew keeps its
// face. Free of the window.

import type { HeldOn, Project } from "../core/types";

/** By project: the face the page last put on the bar, and the last offer it saw. */
const fresh = new Map<string, { put: HeldOn; seen: HeldOn }>();

/** The page has just put the material on the axis, the usual way in. */
export const beginStartFace = (id: string): void => void fresh.set(id, { put: "tip", seen: "tip" });

/** A face was said: it is left as it is from now on. */
export const endStartFace = (id: string): void => void fresh.delete(id);

/** The face the page went to put on was refused: the bar keeps the one it has, and the next offer is followed. */
export function startFaceRefused(project: Project): void {
  const at = fresh.get(project.id);
  if (at) at.put = project.base.heldOn ?? "tip";
}

/** The face to put on the bar now that the core offers `startsOn`, or null to leave it. */
export function startFaceNow(project: Project, startsOn: HeldOn): HeldOn | null {
  const at = fresh.get(project.id);
  if (!at || project.base.held !== "axis") return null;
  if ((project.base.heldOn ?? "tip") !== at.put) {
    fresh.delete(project.id);
    return null;
  }
  if (startsOn === at.seen) return null;
  at.seen = at.put = startsOn;
  return startsOn;
}
