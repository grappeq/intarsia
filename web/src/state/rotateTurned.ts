// What the Rotate mode turns, worked out of a project as it is now: for the screens that show it, and again when a turn typed or
// swung to is made, so that it is made of what is there then. Free of the window.

import type { PlacedModel, Project } from "../core/types";
import { freshPivot, stampOf } from "../model/rotateSums";
import { exactAnglesOfPlacing, tidyAngle, type Angles } from "../model/turnAngles";
import type { V3 } from "../model/turnRings";
import { ANCHORS } from "./anchors";
import { partsIn, type ZRef } from "./arrangeParts";
import { forgetPivot, pivotNow, shownAngles, zCount } from "./rotateMode";

/** What a turn was asked of: the project, what of it was selected, and the reference point. */
export interface Target {
  project: string;
  shapes: readonly number[];
  parts: readonly number[];
  anchor: number;
  zRef: ZRef;
}

export interface Turned {
  target: Target;
  /** The one part selected alone, or null. */
  part: PlacedModel | null;
  parts: readonly number[];
  shapes: readonly number[];
  pivot: V3;
  /** Names the project, the selection and the reference point: what the kept point is of. */
  key: string;
  /** What is turned as it lies: another and it has changed. */
  stamp: string;
  /** The exact angles now: a part's as it is kept, and for a selection 0, 0 and how far it has been turned about Z. */
  exact: Angles;
  /** The same as the fields show them. */
  angles: Angles;
}

/** `target` as `project` has it; null for another project, or with any of it gone, or for nothing. */
export function turnedNow(project: Project, target: Target): Turned | null {
  const { shapes, parts, anchor, zRef } = target;
  const design = project.design;
  if (project.id !== target.project || !design) return null;
  const models = partsIn(design, parts);
  if (models.length !== parts.length || !shapes.every((id) => design.regions.some((region) => region.id === id))) return null;
  const fresh = freshPivot(design, shapes, parts, ANCHORS[anchor].at, zRef, project.base.thickness);
  if (!fresh) return null;
  const key = `${project.id}|${shapes.join(",")}|${parts.join(",")}|${anchor}|${zRef}`;
  const stamp = stampOf(design, shapes, parts);
  const part = shapes.length === 0 && parts.length === 1 ? models[0] : null;
  const exact: Angles = part ? exactAnglesOfPlacing(part, shownAngles(part.id)) : [0, 0, zCount(`${shapes.join(",")}|${parts.join(",")}`, stamp)];
  return { target, part, parts, shapes, pivot: pivotNow(key, stamp, fresh), key, stamp, exact, angles: [tidyAngle(exact[0]), tidyAngle(exact[1]), tidyAngle(exact[2])] };
}

/** With nothing selected the point kept is let go of, so that it is taken anew when something is selected again. */
export function noteSelected(count: number): void {
  if (count === 0) forgetPivot();
}
