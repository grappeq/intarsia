// Small projects for the tests of a part's two faces: one part, its shapes of both faces, steps. Test only.

import type { Design, Feature, FoundShape, PlacedModel, Project, Ring, Step } from "../core/types";
import { newProject } from "../state/model";

export const FP = "b".repeat(64);

export const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];

/** A part 40 by 30 by 10 with its box from (10, 10). */
export const plate = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: FP, name: "plate.step", up: "+z", at: [10, 10], size: [40, 30, 10], ...extra });

export const feature = (key: string, extra: Partial<Feature> = {}): Feature => ({ model: 1, key, kind: "area", floor: 4, ...extra });

/** What the core finds of the plate from above: its outline, a pocket in its top and a round hole right through. */
export const topShapes = (): FoundShape[] => [
  { outer: square(10, 10, 50, 40), holes: [], feature: feature("outline@20.00,15.00,0.00", { kind: "outline", floor: 0 }) },
  { outer: square(20, 18, 40, 32), holes: [], feature: feature("area@20.00,15.00,6.00", { top: 10, floor: 6 }) },
  { outer: square(14, 14, 18, 18), holes: [], feature: feature("hole@16.00,16.00,0.00", { kind: "hole", floor: 0, top: 10, hole: { diameter: 4, end: "through" } }) },
];

/** What the core finds of it from below, as the material lies with thickness 12: a recess 4 up and the same hole. */
export const bottomShapes = (): FoundShape[] => [
  { outer: square(10, 10, 50, 40), holes: [], feature: feature("bottom:outline@20.00,15.00,10.00", { kind: "outline", floor: 2 }) },
  { outer: square(14, 14, 24, 36), holes: [], feature: feature("bottom:area@9.00,15.00,4.00", { top: 12, floor: 8 }) },
  { outer: square(14, 14, 18, 18), holes: [], feature: feature("bottom:hole@16.00,16.00,10.00", { kind: "hole", floor: 0, top: 12, hole: { diameter: 4, end: "through" } }) },
];

export const turn = (id = "t1", extra: Partial<Step> = {}): Step => ({ id, name: "Turn over", material: "hardwood", regionIds: [], task: { type: "turn", about: "y", angle: 180 }, ...extra });
export const pocket = (id: string, regionIds: number[]): Step =>
  ({ id, name: id, material: "hardwood", regionIds, task: { type: "pocket", depth: 2, startDepth: 0, pattern: "offset", direction: "longer", clearingToolIds: [], rest: false, fromModel: {} } }) as unknown as Step;

/** A drawing with the plate placed and no shapes yet. */
export const bare = (): Design => ({ sourceName: "plate", width: 70, height: 50, scale: 1, mirror: false, regions: [], models: [plate()] });

/** A project with the plate, its steps, and, with `shapes`, those written (ids from 0 in the order given). */
export function project(steps: Step[], shapes: FoundShape[] = []): Project {
  const base = newProject("probe");
  const design: Design = { ...bare(), layers: shapes.length > 0 ? [{ id: 0, name: "Layer 1" }, { id: 1, name: "plate.step", locked: true, model: 1 }] : undefined, regions: shapes.map((s, id) => ({ id, layer: 1, outer: s.outer, holes: s.holes, feature: s.feature })) };
  return { ...base, base: { ...base.base, thickness: 12 }, design, steps };
}
