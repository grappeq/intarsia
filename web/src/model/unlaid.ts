// A part that stands higher than the stock is thick cannot be laid on its other face (`placed_as_lying` in the core): it has no
// shapes seen from there, and what was kept of them would hang below the stock's bottom, which a project cannot be saved with. Such a
// part has its underside shapes that no step holds taken out of the drawing, and those a step holds marked lost (cut by nothing, so
// that the step says it lacks them, with their heights kept in range), in the change that makes it so. Free of the window and the core.

import type { DesignRegion, Feature, PlacedModel, Project } from "../core/types";
import { isUnderside } from "./shapeFaces";

/** The least a lift or a height is taken to be: the core's `SLACK` in `turn/place.rs`. */
const SLACK = 1e-6;

/** True for a part that stands higher than the material is thick, with its lift: it cannot be laid on its other face. */
export function cannotLayOver(model: Pick<PlacedModel, "lift" | "size">, thickness: number): boolean {
  const lift = (model.lift ?? 0) > SLACK ? model.lift! : 0;
  return lift + (model.size?.[2] ?? 0) > thickness + SLACK;
}

/** The core's words for a part that cannot be laid over, for its card. */
export const unlaidWords = (name: string): string => `"${name}" stands higher than the material is thick, so it cannot be laid on its other face.`;

/** A feature with every height no lower than the bottom, for a shape that is cut by nothing and has to be a shape a project can keep. */
function inRange(feature: Feature): Feature {
  const up = (value: number) => Math.max(0, value);
  const out: Feature = { ...feature, floor: up(feature.floor), lost: true };
  if (feature.top !== undefined) out.top = up(feature.top);
  if (feature.hole?.tip !== undefined) out.hole = { ...feature.hole, tip: up(feature.hole.tip) };
  if (feature.areas) out.areas = feature.areas.map((area) => ({ ...area, floor: up(area.floor), ...(area.top !== undefined ? { top: up(area.top) } : {}) }));
  return out;
}

/**
 * The project with the underside shapes of every part that cannot be laid over taken out where no step holds them, and marked lost
 * where one does. The same project where there is nothing of the kind.
 */
export function withUndersideUnlaid(project: Project): Project {
  const design = project.design;
  if (!design || !design.regions.some((region) => isUnderside(region.feature))) return project;
  const unlaid = new Set((design.models ?? []).filter((model) => cannotLayOver(model, project.base.thickness)).map((model) => model.id));
  if (unlaid.size === 0) return project;
  const used = new Set(project.steps.flatMap((step) => step.regionIds));
  let changed = false;
  const regions: DesignRegion[] = [];
  for (const region of design.regions) {
    if (!isUnderside(region.feature) || !unlaid.has(region.feature!.model)) regions.push(region);
    else if (!used.has(region.id)) changed = true;
    else {
      const lost = region.feature!.lost === true && JSON.stringify(inRange(region.feature!)) === JSON.stringify(region.feature);
      if (lost) regions.push(region);
      else {
        changed = true;
        regions.push({ ...region, feature: inRange(region.feature!) });
      }
    }
  }
  return changed ? { ...project, design: { ...design, regions } } : project;
}
