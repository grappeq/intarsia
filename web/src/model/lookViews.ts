// What "Look from" offers in the stock view and what it says, and the question to the core for the view chosen. On the bed and in a list
// of quarter angles a choice is a face (`lookFaces.ts`); in a list with a slant it is an angle that was cut, and the view is the core's
// (`seenAtAngle`, `anglePage`). Free of the window.

import type { CoreApi } from "../core/protocol";
import type { AnglePage, BarShape, Face, Project, SeenAtAngle, SeenFrom, TimelineStep } from "../core/types";
import { barOf } from "../state/axisWords";
import { lookChoices, seenFromNote } from "./lookFaces";
import { coreAngle, hasSlantTurn } from "./slant";

/** What the stock is looked at from, besides Above and Below: a face of the material, or an angle of the bar. */
export type Look = Face | number;

/** One choice of "Look from": what it looks from, its chip and what the chip says of itself. */
export interface LookButton {
  look: Look;
  label: string;
  title: string;
}

/** The angle a face of a bar is up at. The two ends are up at none. */
const FACE_ANGLE: Partial<Record<Face, number>> = { top: 0, back: 90, bottom: 180, front: 270 };

/**
 * The angles steps of the list have cut at, up to point `at`, in the order of their first cut. A turn cuts nothing; nor does a step with
 * no file, a suppressed one or one that could not be done.
 */
export function cutAngles(steps: readonly TimelineStep[], at: number): number[] {
  const angles: number[] = [];
  for (const step of steps.slice(0, Math.max(0, at))) {
    if (step.byHand || step.suppressed || step.errors.length > 0 || step.file === null) continue;
    if (step.side?.angle === undefined || step.side.turnsOnAxis) continue;
    const angle = coreAngle(step.side.angle);
    if (!angles.includes(angle)) angles.push(angle);
  }
  return angles;
}

/** The choices of "Look from" besides Above and Below at point `at` of the list of `project`. */
export function lookButtons(steps: readonly TimelineStep[], at: number, project: Project): LookButton[] {
  if (project.base.held === "axis" && hasSlantTurn(project)) {
    return cutAngles(steps, at).map((angle) => ({ look: angle, label: `${angle}°`, title: `The stock as it stands here, seen with the bar turned to ${angle}°` }));
  }
  const bar = barOf(project);
  return lookChoices(steps, at, bar).map(({ face, label }) => ({
    look: face,
    label,
    title:
      bar === "round"
        ? `The stock as it stood when the bar was last at ${FACE_ANGLE[face]}°, with what was cut from there`
        : `The stock as it stood when the ${label.toLowerCase()} was up, with what was cut from it`,
  }));
}

/** What the core gave for a look: what places the heights, the heights, and for an angle the page of the bar turned to it. */
export interface Seen {
  seen: SeenFrom | SeenAtAngle;
  heights: Float32Array;
  page?: AnglePage;
}

type Ask = <K extends "seenFrom" | "seenAtAngle" | "anglePage">(name: K, ...args: Parameters<CoreApi[K]>) => Promise<ReturnType<CoreApi[K]>>;

/**
 * The view of `look` at point `at` of the list worked out for `project`; null where none is to be had. A view of an angle is given only
 * with the page of that angle, and only where both are of the angle asked for.
 */
export async function askLook(call: Ask, project: Project, at: number, look: Look): Promise<Seen | null> {
  try {
    if (typeof look !== "number") return await call("seenFrom", project, at, look);
    const given = await call("seenAtAngle", project, at, look);
    if (!given || coreAngle(given.seen.angle) !== coreAngle(look)) return null;
    const page = await call("anglePage", project, look);
    return page && coreAngle(page.angle) === coreAngle(look) ? { ...given, page } : null;
  } catch {
    return null;
  }
}

/** The status line of a view chosen: `seen` undefined while it is asked for, null where none is to be had. */
export function lookStatus(look: Look, seen: Seen | null | undefined, bar: BarShape | undefined): string {
  if (typeof look === "number") {
    if (seen === null) return `No view at ${look}° is to be had here: work the stock out again. The stock is shown as it lies.`;
    return seen ? `Seen with the bar turned to ${look}°, as the stock stands here.` : `Looking with the bar turned to ${look}°…`;
  }
  if (seen) return seenFromNote(look, bar);
  if (bar === "round") return seen === null ? `No view at ${FACE_ANGLE[look]}° is kept here: work the stock out again.` : `Looking with the bar at ${FACE_ANGLE[look]}°…`;
  return seen === null ? "No view of that face is kept here: work the stock out again." : "Looking at it from that face…";
}

/**
 * Why "Compare with the part" is disabled in a view, or undefined where the colours can be drawn. A view of an angle, and on the axis
 * (`bar`) a face's view too, comes with no difference from the parts. A round bar's face views are named by their angles.
 */
export function notComparedWords(view: Seen | null | undefined, bar?: BarShape): string | undefined {
  if (!view) return undefined;
  if (view.page || bar === "round") return "not from an angle";
  return bar ? "not from a face" : undefined;
}

/**
 * The line of the stock's detail in a list with a slant: how much fuller than it is the stock may be said, about a cell and a half of the
 * view shown (`cell`, mm), rounded up to a tenth.
 */
export function fullerWords(project: Project, cell: number): string | null {
  if (project.base.held !== "axis" || !hasSlantTurn(project) || !(cell > 0)) return null;
  const mm = Math.ceil(cell * 1.5 * 10 - 1e-6) / 10;
  return `At a slant the stock may be said up to ${mm} mm fuller than it is.`;
}
