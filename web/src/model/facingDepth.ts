// How deep a new Facing goes where a part lies lower in the stock than the stock's top: down to the part's top. The number is
// filled in as if typed, and follows the facing's area only for as long as nobody has typed another. Free of the window and the core.

import type { Design, FacingOp, PlacedModel, Step, Task } from "../core/types";
import { boxOf, modelBox, type Box } from "../state/arrange";
import { toThousandths } from "./depths";
import { standing, type Rot } from "./lie";
import { isSlantRotation } from "./slant";

/** How high a part's top lies above the stock's bottom, mm. */
export const partTop = (model: Pick<PlacedModel, "lift" | "size">): number => (model.lift ?? 0) + model.size[2];

/** A facing from the stock's surface: not one that trims what stands above it, nor one that starts below it. */
const fromSurface = (task: Task): task is FacingOp => task.type === "facing" && !task.aboveAuto && !(task.above > 0) && !((task.startDepth ?? 0) > 0);

/** The box round shapes of the drawing, a part's among them, as they lie on the stock: mirrored if asked, then scaled, as the core's `Design::placed_regions`. */
function boxOnStock(design: Design, ids: readonly number[]): Box | null {
  const box = boxOf(design.regions.filter((r) => ids.includes(r.id)));
  if (!box) return null;
  const [x0, x1] = design.mirror ? [design.width - box[2], design.width - box[0]] : [box[0], box[2]];
  return [x0 * design.scale, box[1] * design.scale, x1 * design.scale, box[3] * design.scale];
}

/**
 * How far below the top of stock `thickness` mm thick a facing ends that just reaches the parts in its area: the highest top of
 * them, so that none is cut into, to the thousandth. The area is the box round its shapes with its margin, as it lies on the
 * stock, or the whole stock without any. A part counts by the box round it. `thickness` is the stock's as the material lies at the step and `lie` how it lies there (null: the first). Null where no part lies in it, where one reaches the stock's top, and for what is
 * no facing from the stock's surface.
 */
export function facingDepthToPart(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined, thickness: number, lie: Rot | null = null): number | null {
  const task = step.task;
  // With an edge up the face of the part that comes up is not its top, which this does not work out: no depth follows the part there.
  // Nor at a slant, where the parts do not lie as drawn.
  if (!fromSurface(task) || (lie && (isSlantRotation(lie) || !standing(lie)))) return null;
  let parts = design?.models ?? [];
  if (design && step.regionIds.length > 0) {
    const area = boxOnStock(design, step.regionIds);
    if (!area) return null;
    const m = task.margin;
    parts = parts.filter((part) => {
      const box = modelBox(part);
      return box[0] < area[2] + m && box[2] > area[0] - m && box[1] < area[3] + m && box[3] > area[1] - m;
    });
  }
  if (parts.length === 0) return null;
  const depth = toThousandths(thickness - Math.max(...parts.map(partTop)));
  return depth > 0 ? depth : null;
}

/** A new step, a facing's depth filled in from the parts in its area. Any other step, and a facing with none to go by, as it is. */
export function withDepthToPart(step: Step, design: Design | null | undefined, thickness: number, lie: Rot | null = null): Step {
  const depth = facingDepthToPart(step, design, thickness, lie);
  return depth === null || step.task.type !== "facing" ? step : { ...step, task: { ...step.task, depth } };
}

/**
 * The step `next`, which is `was` with other shapes or another margin: a facing that still has the depth it was filled in with,
 * `usual` where no part gave one, gets the one for its new area. A depth somebody typed stays.
 */
export function withDepthFollowing(was: Step, next: Step, design: Design | null | undefined, thickness: number, usual: number, lie: Rot | null = null): Step {
  if (!fromSurface(was.task) || !fromSurface(next.task) || was.task.depth !== (facingDepthToPart(was, design, thickness, lie) ?? usual)) return next;
  const depth = facingDepthToPart(next, design, thickness, lie) ?? usual;
  return depth === next.task.depth ? next : { ...next, task: { ...next.task, depth } };
}
