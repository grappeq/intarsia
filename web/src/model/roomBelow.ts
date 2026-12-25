// How large a part off the stock's bottom may be made, with a point of it kept as high as it is: not so large that it reaches the
// bottom. Put down on it, it could not be told from one that was stood there, and made smaller again it would stay down: every cut
// on it would then be deeper by its lift. A part that stands on the bottom stands on it at every size, and has no such limit.

import type { PlacedModel } from "../core/types";
import { scaleOf } from "./scaledPart";

/** What is left under a part at the least, mm: more than a round underside, read anew at each size, can lie lower by. */
const LEFT = 0.02;

/** A lift no larger is none: the core's `SLACK` in `turn/place.rs`. */
export const SLACK = 1e-6;

/** The scale at which a part, scaled about a point `z` above the stock's bottom, reaches the bottom; no end where it stands on it, or grows up only. */
function reaches(model: PlacedModel, z: number): number {
  const lift = model.lift ?? 0;
  const under = z - lift;
  return lift <= SLACK || under <= SLACK ? Infinity : (scaleOf(model) * (z - LEFT)) / under;
}

/** The most whole percent of its file's size the part may be made; no end where nothing limits it. Never less than what it is. */
export const mostPercent = (model: PlacedModel, z: number): number => Math.max(scaleOf(model) * 100, Math.floor(reaches(model, z) * 100));

/** Why the part cannot be made `scale` times its file's size about a point that high, in few words, or null where it can. */
export function belowFault(model: PlacedModel, scale: number, z: number): string | null {
  if (scale <= scaleOf(model) || scale <= reaches(model, z)) return null;
  const most = Math.floor(reaches(model, z) * 100);
  return most > scaleOf(model) * 100 ? `Up to ${most}%: larger reaches the stock's bottom` : "Larger reaches the stock's bottom";
}
