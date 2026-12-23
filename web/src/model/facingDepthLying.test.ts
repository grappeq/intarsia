// The depth a new Facing is filled in with once the material has been turned: down to the part as it lies where the step stands,
// turned over, spun on the bed or with an edge up, and never into it. Free of the core.

import { describe, expect, it } from "vitest";

import type { Design, DesignRegion, FacingOp, PlacedModel, Ring, Step } from "../core/types";
import { modelBox } from "../state/arrange";
import { facingDepthToPart, partTop, partTopLying, withDepthFollowing, withDepthToPart } from "./facingDepth";
import { ALL_LIES, FIRST_LIE, lieOfAngle, moved, pointLying, sizeLying, upOf, type Move, type Rot } from "./lie";
import { slantRotation } from "./slant";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];

/** A stock 110 by 70 and 10 thick as it first lies. */
const STOCK = [110, 70, 10] as const;
/** A part 40 by 30 and 6 high at 20, 25, lifted 1: 3 mm of material over it, 1 under it, and no two of its sides as far from the stock's. */
const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "a".repeat(64), name: "1.step", up: "+z", at: [20, 25], size: [40, 30, 6], lift: 1, ...extra });
const outline: DesignRegion = { id: 11, layer: 1, outer: square(20, 25, 60, 55), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } };
/** A drawn shape over no part. */
const apart: DesignRegion = { id: 4, layer: 0, outer: square(80, 5, 100, 15), holes: [] };
const design = (models: PlacedModel[] = [part()]): Design => ({
  sourceName: "", width: STOCK[0], height: STOCK[1], scale: 1, mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "1.step", model: 1 }],
  regions: [outline, apart],
  models,
});
const facing = (regionIds: number[] = [], task: Partial<FacingOp> = {}): Step =>
  ({ id: "f", name: "Facing 1", material: "hardwood", regionIds, task: { type: "facing", above: 0, depth: 0.5, margin: 0, pattern: "raster", toolId: null, ...task } }) as Step;

const lieBy = (...moves: Move[]): Rot => moves.reduce((lie, move) => moved(lie, move), FIRST_LIE);
const thick = (lie: Rot): number => sizeLying(lie, STOCK)[2];
const depth = (lie: Rot | null, models?: PlacedModel[], regionIds: number[] = []) => facingDepthToPart(facing(regionIds), design(models), lie ? thick(lie) : STOCK[2], lie);

/** The part's top as it lies, by another way: its eight corners laid as the core lays a point, and the highest of them. */
const topByCorners = (model: PlacedModel, lie: Rot): number => {
  const [x0, y0, x1, y1] = modelBox(model);
  const lift = model.lift ?? 0;
  return Math.max(...[x0, x1].flatMap((x) => [y0, y1].flatMap((y) => [lift, lift + model.size[2]].map((z) => pointLying(lie, STOCK, [x, y, z])[2]))));
};

describe("a part's top as the material lies", () => {
  it("is the highest of its corners in every one of the 24 lies", () => {
    expect(ALL_LIES).toHaveLength(24);
    for (const lie of ALL_LIES) for (const model of [part(), part({ lift: 0 }), part({ turn: 90 }), part({ turn: 30 }), part({ at: [0, 0], lift: 4 })]) expect(partTopLying(model, thick(lie), lie)).toBeCloseTo(topByCorners(model, lie), 9);
  });
  it("is its first top with no lie named", () => {
    expect(partTopLying(part(), 10, null)).toBe(partTop(part()));
  });
});

describe("a new facing's depth once the material is turned", () => {
  it("turned over, about X or about Y, is the material that lay under the part, not what lay over it", () => {
    for (const about of ["x", "y"] as const) {
      const over = lieBy({ about, angle: 180 });
      expect(upOf(over)).toBe("bottom");
      // 3 mm over the part as it first lay, 1 mm under it: turned over, 1 mm lies over it.
      expect(depth(null)).toBe(3);
      expect(depth(over)).toBe(1);
      expect(depth(over, undefined, [11])).toBe(1);
    }
  });

  it("turned over with the part on the stock's bottom follows no part: 4 mm there would be cut out of the part", () => {
    const over = lieBy({ about: "y", angle: 180 });
    const onBottom = [part({ lift: 0 })];
    expect(depth(null, onBottom)).toBe(4);
    expect(depth(over, onBottom)).toBeNull();
    const step = facing();
    expect(withDepthToPart(step, design(onBottom), 10, over)).toBe(step);
  });

  it("turned over and back is what it first was, and spun on the bed it does not change", () => {
    expect(depth(lieBy({ about: "x", angle: 180 }, { about: "x", angle: 180 }))).toBe(3);
    expect(depth(lieBy({ about: "x", angle: 180 }, { about: "y", angle: 180 }))).toBe(3);
    for (const angle of [90, 180, 270] as const) {
      expect(depth(lieBy({ about: "z", angle }))).toBe(3);
      expect(depth(lieBy({ about: "y", angle: 180 }, { about: "z", angle }))).toBe(1);
    }
  });

  it("with an edge up is down to the side of the part that looks to that edge", () => {
    // The part lies from 20 to 60 of 110 across and from 25 to 55 of 70 deep.
    const down: Record<string, number> = { front: 25, back: 15, left: 20, right: 50 };
    for (const lie of ALL_LIES) {
      const up = upOf(lie);
      if (up === "top" || up === "bottom") continue;
      expect(depth(lie), up).toBe(down[up]);
    }
  });

  it("with an edge up counts every part, whatever shapes the facing has: they are that edge's, not the drawing's", () => {
    const frontUp = ALL_LIES.find((lie) => upOf(lie) === "front")!;
    // A second part nearer the front edge, away from the first part's outline as drawn.
    const two = [part(), part({ id: 2, at: [80, 5], size: [20, 10, 6] })];
    expect(depth(frontUp, two)).toBe(5);
    expect(depth(frontUp, two, [11])).toBe(5);
    // On a face it is the part under the shapes that counts.
    expect(depth(lieBy({ about: "y", angle: 180 }), [part(), part({ id: 2, at: [80, 5], size: [20, 10, 6], lift: 0 })], [11])).toBe(1);
  });

  it("is never deeper than the material over the highest part, in any lie", () => {
    const models = [part(), part({ id: 2, at: [70, 2], size: [30, 20, 8], lift: 2 }), part({ id: 3, at: [1, 60], size: [9, 9, 9], lift: 0.5 })];
    for (const lie of ALL_LIES) {
      const over = thick(lie) - Math.max(...models.map((model) => topByCorners(model, lie)));
      const got = depth(lie, models);
      if (over > 0) expect(got).toBeCloseTo(over, 6);
      else expect(got).toBeNull();
    }
  });

  it("takes the shapes as they lie on the stock, the drawing scaled or mirrored, turned over as in the first lie", () => {
    const over = lieBy({ about: "y", angle: 180 });
    const shape: DesignRegion = { id: 5, layer: 0, outer: square(10, 10, 20, 20), holes: [] };
    const small = (x: number, y: number) => [part({ at: [x, y], size: [4, 4, 6] })];
    const under = (x: number, y: number, how: Partial<Design>) => facingDepthToPart(facing([5]), { ...design(small(x, y)), regions: [shape], ...how }, 10, over);
    // Scaled by 2 the shape lies from 20 to 40 on a stock 110 by 70.
    expect(under(25, 25, { width: 55, height: 35, scale: 2 })).toBe(1);
    expect(under(12, 12, { width: 55, height: 35, scale: 2 })).toBeNull();
    // Mirrored on a drawing 110 wide it lies from 90 to 100.
    expect(under(92, 12, { mirror: true })).toBe(1);
    expect(under(12, 12, { mirror: true })).toBeNull();
  });

  it("on the 4th axis at a quarter angle is as with the bar turned so by hand", () => {
    expect(depth(lieOfAngle(0))).toBe(3);
    expect(depth(lieOfAngle(180))).toBe(1);
    for (const angle of [90, 270]) expect(depth(lieOfAngle(angle))).toBe(thick(lieOfAngle(angle)) - topByCorners(part(), lieOfAngle(angle)));
  });

  it("follows no part at a slant, nor where the rotation is none of the lies", () => {
    expect(depth(slantRotation(30))).toBeNull();
    expect(facingDepthToPart(facing(), design(), 10, [[1, 0, 0], [0, 1, 0], [0, 0, -1]])).toBeNull();
  });

  it("follows the shapes of a facing made after a turn over, and leaves a typed depth", () => {
    const over = lieBy({ about: "y", angle: 180 });
    // Filled in with 1 over the part: with a shape over no part it takes the usual depth, and back.
    const made = withDepthToPart(facing([11]), design(), 10, over);
    expect((made.task as FacingOp).depth).toBe(1);
    const moved = withDepthFollowing(made, { ...made, regionIds: [4] }, design(), 10, 0.5, over);
    expect((moved.task as FacingOp).depth).toBe(0.5);
    const typed = { ...made, task: { ...made.task, depth: 3 } as FacingOp };
    expect((withDepthFollowing(typed, { ...typed, regionIds: [4] }, design(), 10, 0.5, over).task as FacingOp).depth).toBe(3);
  });
});
