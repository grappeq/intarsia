import { describe, expect, it } from "vitest";
import type { Design, PlacedModel } from "../core/types";
import { partPickable, partTurnedInPlace } from "../state/arrangeParts";
import { aboutZ, quarterAbout } from "./turnAbout";
import { AXES, axisVector, boxOfPart, easedQuarter, handleSpots, isClick, partAfterTurn, partBox3, pickAction, pressTracker, quarterAt, ringOff, ringRadius, ringTangent, rotated, SPREAD_DEGREES, swingPose, turnedAbout, turnLabel, type V3 } from "./turnRings";

const near = (a: readonly number[], b: readonly number[]) => a.every((v, i) => Math.abs(v - b[i]) < 1e-9);
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

describe("a ring's arrow", () => {
  it("points the way sign · (axis × point) says, along the ring, for each axis and sign", () => {
    // Axis, point on its ring, and the way a quarter turn with sign 1 moves it.
    const cases: [("x" | "y" | "z"), V3, V3][] = [
      ["x", [0, 0, 1], [0, -1, 0]],
      ["x", [0, 1, 0], [0, 0, 1]],
      ["y", [0, 0, 1], [1, 0, 0]],
      ["y", [1, 0, 0], [0, 0, -1]],
      ["z", [0, -1, 0], [1, 0, 0]],
      ["z", [1, 0, 0], [0, 1, 0]],
    ];
    for (const [axis, r, way] of cases) {
      expect(near(ringTangent(axis, 1, r), way), `${axis} ${r}`).toBe(true);
      expect(near(ringTangent(axis, -1, r), way.map((v) => -v)), `${axis} ${r} -1`).toBe(true);
    }
  });

  it("is of length 1, across the point and the axis", () => {
    for (const axis of AXES) {
      for (const sign of [1, -1] as const) {
        const r: V3 = axis === "z" ? [0.6, 0.8, 0] : axis === "x" ? [0, 0.6, 0.8] : [0.8, 0, 0.6];
        const t = ringTangent(axis, sign, r);
        expect(Math.hypot(...t)).toBeCloseTo(1, 12);
        expect(dot(t, r)).toBeCloseTo(0, 12);
        expect(dot(t, axisVector(axis))).toBeCloseTo(0, 12);
      }
    }
  });

  it("agrees with the toolbar's words", () => {
    const top: V3 = [0, 0, 1];
    const front: V3 = [0, -1, 0];
    // About X the top goes to the front (-Y) or the back (+Y); about Y to the right (+X) or the left.
    expect(ringTangent("x", 1, top)[1]).toBeLessThan(0);
    expect(turnLabel("x", 1)).toMatch(/the top goes to the front/);
    expect(ringTangent("x", -1, top)[1]).toBeGreaterThan(0);
    expect(turnLabel("x", -1)).toMatch(/the top goes to the back/);
    expect(ringTangent("y", 1, top)[0]).toBeGreaterThan(0);
    expect(turnLabel("y", 1)).toMatch(/the top goes to the right/);
    expect(ringTangent("y", -1, top)[0]).toBeLessThan(0);
    expect(turnLabel("y", -1)).toMatch(/the top goes to the left/);
    // About Z, anticlockwise from above: the front point goes to the right.
    expect(ringTangent("z", 1, front)[0]).toBeGreaterThan(0);
    expect(turnLabel("z", 1)).toBe("Turn a quarter about Z: anticlockwise seen from above");
    expect(turnLabel("z", -1)).toBe("Turn a quarter about Z: clockwise seen from above");
    expect(turnLabel("x", 1)).toBe("Turn a quarter about X: the top goes to the front");
  });

  it("is where the first view sees it: in front of the middle or above it, and the two point away from each other", () => {
    for (const axis of AXES) {
      const [plus, minus] = handleSpots(axis);
      expect(plus.sign).toBe(1);
      expect(minus.sign).toBe(-1);
      for (const spot of [plus, minus]) {
        expect(Math.hypot(...spot.point)).toBeCloseTo(1, 12);
        expect(dot(spot.point, axisVector(axis))).toBeCloseTo(0, 12);
        expect(near(spot.tangent, ringTangent(axis, spot.sign, spot.point))).toBe(true);
        // Seen from the first camera: on the side of the part that faces it.
        expect(dot(spot.point, [0, -0.77, 0.64])).toBeGreaterThan(0.5);
      }
      // Pointing away from each other: moving each along its arrow takes it from the other.
      expect(dot(plus.tangent, minus.tangent)).toBeLessThan(0.95);
      const apart = (a: V3, b: V3) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
      const step = (s: { point: V3; tangent: V3 }): V3 => [s.point[0] + s.tangent[0] * 0.01, s.point[1] + s.tangent[1] * 0.01, s.point[2] + s.tangent[2] * 0.01];
      expect(apart(step(plus), minus.point)).toBeGreaterThan(apart(plus.point, minus.point));
      // The two lie the spread apart, either side of the point that faces the camera.
      const angle = (Math.acos(Math.min(1, dot(plus.point, minus.point))) * 180) / Math.PI;
      expect(angle).toBeCloseTo(SPREAD_DEGREES * 2, 6);
    }
  });

  it("is found for a view along the axis, too", () => {
    const [plus] = handleSpots("z", [0, 0, 1]);
    expect(Math.hypot(...plus.point)).toBeCloseTo(1, 12);
  });
});

describe("the quarter turn as seen", () => {
  it("begins at nothing, ends at a quarter, and is gentle at both ends", () => {
    expect(easedQuarter(0)).toBe(0);
    expect(easedQuarter(1)).toBe(1);
    expect(easedQuarter(0.5)).toBeCloseTo(0.5, 12);
    expect(easedQuarter(0.1)).toBeLessThan(0.1);
    expect(easedQuarter(0.9)).toBeGreaterThan(0.9);
    expect(easedQuarter(-3)).toBe(0);
    expect(easedQuarter(7)).toBe(1);
    expect(easedQuarter(NaN)).toBe(0);
  });

  it("takes a point along the ring the way the arrow points, and ends where the quarter turn puts it", () => {
    for (const axis of AXES) {
      for (const sign of [1, -1] as const) {
        // Moved a little the way of the sign's own arrow.
        const own = handleSpots(axis).find((s) => s.sign === sign)!;
        const soon = rotated(quarterAt(axis, sign, 0.05), own.point);
        expect(dot([soon[0] - own.point[0], soon[1] - own.point[1], soon[2] - own.point[2]], own.tangent)).toBeGreaterThan(0);
        expect(near(rotated(quarterAt(axis, sign, 0), own.point), own.point)).toBe(true);
      }
    }
    // The whole quarter: the top goes to the front about X, to the right about Y; the front goes to the right about Z.
    expect(near(rotated(quarterAt("x", 1, 1), [0, 0, 1]), [0, -1, 0])).toBe(true);
    expect(near(rotated(quarterAt("x", -1, 1), [0, 0, 1]), [0, 1, 0])).toBe(true);
    expect(near(rotated(quarterAt("y", 1, 1), [0, 0, 1]), [1, 0, 0])).toBe(true);
    expect(near(rotated(quarterAt("y", -1, 1), [0, 0, 1]), [-1, 0, 0])).toBe(true);
    expect(near(rotated(quarterAt("z", 1, 1), [0, -1, 0]), [1, 0, 0])).toBe(true);
    expect(near(rotated(quarterAt("z", -1, 1), [0, -1, 0]), [-1, 0, 0])).toBe(true);
  });

  it("turns a part's corner about the part's middle", () => {
    const centre: V3 = [10, 20, 5];
    expect(near(turnedAbout(quarterAt("z", 1, 1), centre, [14, 20, 5]), [10, 24, 5])).toBe(true);
    expect(near(turnedAbout(quarterAt("x", 1, 0), centre, [14, 21, 7]), [14, 21, 7])).toBe(true);
    // The middle stays.
    expect(near(turnedAbout(quarterAt("y", 1, 0.4), centre, centre), centre)).toBe(true);
  });
});

describe("the box of a part", () => {
  it("has its middle and half of each size, where the part lies", () => {
    const triangles = new Float32Array([0, 0, 0, 10, 0, 0, 0, 4, 2]);
    expect(boxOfPart({ triangles, at: [5, 6, 1] })).toEqual({ centre: [10, 8, 2], half: [5, 2, 1] });
    expect(boxOfPart({ triangles: new Float32Array(0), at: [1, 2, 3] })).toEqual({ centre: [1, 2, 3], half: [0, 0, 0] });
  });

  it("is ringed beyond its farthest corner, and never by nothing", () => {
    expect(ringRadius([3, 4, 0])).toBeGreaterThan(5);
    expect(ringRadius([10, 1, 1])).toBeGreaterThan(10);
    expect(ringRadius([0, 0, 0])).toBeGreaterThan(0);
  });
});

describe("a click on the view", () => {
  const pickable = (id: number) => id !== 9;
  const click = (more: Partial<Parameters<typeof pickAction>[0]> = {}) => pickAction({ moved: false, hit: null, add: false, editing: true, pickable, ...more });

  it("is a click where the pointer stayed within a few pixels, and a drag of the view where it went further", () => {
    expect(isClick({ x: 10, y: 10 }, { x: 12, y: 11 })).toBe(true);
    expect(isClick({ x: 10, y: 10 }, { x: 10, y: 10 })).toBe(true);
    expect(isClick({ x: 10, y: 10 }, { x: 14, y: 10 })).toBe(false);
    expect(isClick({ x: 10, y: 10 }, { x: 20, y: 30 })).toBe(false);
  });

  it("selects the part it is on, or adds it with a key", () => {
    expect(click({ hit: 3 })).toEqual({ type: "clickPart", id: 3, add: false });
    expect(click({ hit: 3, add: true })).toEqual({ type: "clickPart", id: 3, add: true });
  });

  it("clears the selection on nothing, unless a key is held", () => {
    expect(click()).toEqual({ type: "setSelection", ids: [] });
    expect(click({ add: true })).toBeNull();
  });

  it("does nothing for a drag, while shapes are picked, or on a part that cannot be selected", () => {
    expect(click({ moved: true, hit: 3 })).toBeNull();
    expect(click({ moved: true })).toBeNull();
    expect(click({ editing: false, hit: 3 })).toBeNull();
    expect(click({ editing: false })).toBeNull();
    expect(click({ hit: 9 })).toBeNull();
  });
});

describe("a ring that is greyed", () => {
  it("is X and Y as the toolbar greys them, and never Z", () => {
    expect(ringOff("x", "Not read")).toBe("Not read");
    expect(ringOff("y", "Not read")).toBe("Not read");
    expect(ringOff("z", "Not read")).toBeNull();
    expect(ringOff("x", null)).toBeNull();
  });
});

const FP = "a".repeat(64);
const bracket: PlacedModel = { id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [40, 20, 6] };
const plate: PlacedModel = { id: 2, fingerprint: FP, name: "plate.step", up: "+y", at: [100, 10], size: [30, 14, 8], lift: 2, turn: 90 };
const board = (extra: Partial<Design> = {}): Design => ({
  sourceName: "t.svg",
  width: 200,
  height: 100,
  scale: 1,
  mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
  regions: [],
  models: [bracket, plate],
  ...extra,
});

describe("the swing", () => {
  const corners = (box: { centre: V3; half: V3 }): V3[] => {
    const out: V3[] = [];
    for (const a of [-1, 1]) for (const b of [-1, 1]) for (const c of [-1, 1]) out.push([box.centre[0] + a * box.half[0], box.centre[1] + b * box.half[1], box.centre[2] + c * box.half[2]]);
    return out;
  };
  const boxOf = (points: V3[]) => {
    const low = [0, 1, 2].map((k) => Math.min(...points.map((p) => p[k])));
    const high = [0, 1, 2].map((k) => Math.max(...points.map((p) => p[k])));
    return { centre: low.map((v, k) => (v + high[k]) / 2) as V3, half: low.map((v, k) => (high[k] - v) / 2) as V3 };
  };

  it("ends where the real turn puts the part, for each axis and sign, with other points kept than the default", () => {
    const anchors: [number, number][] = [[0.5, 0.5], [1, 1], [0, 0.5]];
    for (const model of [bracket, plate]) {
      for (const axis of AXES) {
        for (const sign of [1, -1] as const) {
          for (const anchor of anchors) {
            for (const zRef of ["top", "middle", "bottom"] as const) {
              const design = board();
              const end = partAfterTurn(design, model.id, axis, sign, anchor, zRef)!;
              const label = `${model.id} ${axis} ${sign} ${anchor} ${zRef}`;
              expect(end, label).toBeDefined();
              const [from, to] = [partBox3(model), partBox3(end)];
              // The mesh's corner, as it lies at rest, and every corner of the part's box carried by the mesh's pose at the end.
              const pose = swingPose(axis, sign, from.centre, to.centre, [0, 0, 0], 1);
              const carried = corners(from).map((p) => {
                const turned = turnedAbout(pose.quaternion, from.centre, p);
                return [turned[0] + (to.centre[0] - from.centre[0]), turned[1] + (to.centre[1] - from.centre[1]), turned[2] + (to.centre[2] - from.centre[2])] as V3;
              });
              const got = boxOf(carried);
              expect(near(got.centre, to.centre), label + " centre").toBe(true);
              expect(near(got.half, to.half), label + " half").toBe(true);
              if (axis !== "z") expect(end, label).toEqual(partTurnedInPlace(model, axis, sign, anchor, zRef));
            }
          }
        }
      }
    }
  });

  it("begins where the part lies, and carries the mesh's corner with the box", () => {
    const pose = swingPose("x", 1, [10, 10, 10], [10, 14, 10], [4, 4, 4], 0);
    expect(near(pose.position, [4, 4, 4])).toBe(true);
    expect(near(pose.quaternion, [0, 0, 0, 1])).toBe(true);
    // The box's own middle, at the end, is where the real turn puts it.
    const end = swingPose("z", 1, [10, 10, 10], [12, 7, 10], [10, 10, 10], 1);
    expect(near(end.position, [12, 7, 10])).toBe(true);
  });

  it("is a part that is not in the drawing, nothing", () => {
    expect(partAfterTurn(board(), 9, "x", 1, [0, 0], "top")).toBeUndefined();
  });
});

describe("the arrows against the real turn", () => {
  const apply = (m: readonly (readonly number[])[], v: V3): V3 => [0, 1, 2].map((i) => m[0][i] * v[0] + m[1][i] * v[1] + m[2][i] * v[2] + 0) as V3;
  const basis: V3[] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];

  it("quarter turns put every direction where the core's quarter turn puts it, so that a sign changed in either fails", () => {
    for (const axis of ["x", "y"] as const) {
      for (const sign of [1, -1] as const) {
        for (const v of basis) expect(near(rotated(quarterAt(axis, sign, 1), v), apply(quarterAbout(axis, sign), v)), `${axis} ${sign} ${v}`).toBe(true);
      }
    }
    // About Z a turn of +90 degrees is one quarter of the core's turn about Z.
    for (const sign of [1, -1] as const) {
      for (const v of basis) expect(near(rotated(quarterAt("z", sign, 1), v), apply(aboutZ(sign), v)), `z ${sign} ${v}`).toBe(true);
    }
  });
});

describe("a click on a part on a hidden layer", () => {
  it("does nothing, where the store's own rule says the part cannot be picked", () => {
    const hidden = board({ layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, hidden: true, model: 1 }] });
    const pickable = (id: number) => partPickable(hidden, id);
    expect(pickAction({ moved: false, hit: 1, add: false, editing: true, pickable })).toBeNull();
    expect(pickAction({ moved: false, hit: 2, add: false, editing: true, pickable })).toEqual({ type: "clickPart", id: 2, add: false });
  });
});

describe("the pointers on the view", () => {
  it("make a click of one pointer let go where it was pressed, and a drag of one that went further", () => {
    const press = pressTracker();
    press.down(1, 10, 10, 0);
    expect(press.up(1, 11, 10)).toEqual({ moved: false });
    press.down(1, 10, 10, 0);
    expect(press.up(1, 40, 10)).toEqual({ moved: true });
  });

  it("make nothing of a button that is not the first, of a pointer that was not pressed, or of one cancelled", () => {
    const press = pressTracker();
    press.down(1, 0, 0, 2);
    expect(press.up(1, 0, 0)).toBeNull();
    expect(press.up(7, 0, 0)).toBeNull();
    press.down(1, 0, 0, 0);
    press.cancel(1);
    expect(press.up(1, 0, 0)).toBeNull();
  });

  it("make no click of a pinch, even when one finger is let go alone", () => {
    const press = pressTracker();
    press.down(1, 0, 0, 0);
    press.down(2, 50, 0, 0);
    expect(press.up(2, 50, 0)).toBeNull();
    expect(press.up(1, 0, 0)).toBeNull();
    // After both are up, a new press is a click again.
    press.down(3, 5, 5, 0);
    expect(press.up(3, 5, 5)).toEqual({ moved: false });
  });
});
