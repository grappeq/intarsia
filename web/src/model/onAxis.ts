// A part on the axis of a bar on the 4th axis: its middle half way across the bar and half way up it, as the page's Centre Y and
// Centre Z buttons put it, which a lathe step asks for. Free of the window and the core.

import type { PlacedModel, Project } from "../core/types";
import { modelBox } from "../state/arrange";
import { centreLift } from "../state/arrangeParts";

/** How near the axis a part's middle is taken to be on it, mm: a round part's box is a hair smaller one way than the other. */
export const NEAR_AXIS = 0.01;

type Bar = Pick<Project, "base"> & { design: { height: number; scale: number } | null };

/** `model` with its middle on the axis of a bar `high` across and `thickness` up; one thicker than the bar sits on its bottom. Where it is along the bar stays. */
export function putOnAxis(model: PlacedModel, high: number, thickness: number): PlacedModel {
  const [, y0, , y1] = modelBox(model);
  const { lift: _was, ...rest } = model;
  const lift = centreLift(model, thickness);
  return { ...rest, at: [model.at[0], Math.round((model.at[1] + high / 2 - (y0 + y1) / 2) * 1e6) / 1e6 + 0], ...(lift > 0 ? { lift } : {}) };
}

/** Whether the material is a bar on the 4th axis and the part's middle lies on its axis. */
export function isOnAxis(model: PlacedModel, { base, design }: Bar): boolean {
  if (base.held !== "axis" || !design) return false;
  const there = putOnAxis(model, design.height * design.scale, base.thickness);
  return Math.abs(there.at[1] - model.at[1]) <= NEAR_AXIS && Math.abs((there.lift ?? 0) - (model.lift ?? 0)) <= NEAR_AXIS;
}
