import { describe, expect, it } from "vitest";
import type { Up } from "../core/types";
import { about } from "./rotateSums";
import { rotated, type Axis, type Quat, type V3 } from "./turnRings";
import {
  anglesOfPlacing, anglesOfTurn, axisTurn, dragStep, dragTo, handleAt, ringAngle, ringFrame, seenEdgeOn, sitTurn, startDrag,
  tidyAngle, turnedBy, turnOfAngles, turnOfPlacing, wrapped, type Angles,
} from "./turnAngles";

const AXES: Axis[] = ["x", "y", "z"];
/** How alike two turns are: 1 for the same one, whichever the sign of the quaternion. */
const alike = (a: Quat, b: Quat) => Math.abs(a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]);
const same = (a: Quat, b: Quat) => expect(alike(a, b)).toBeGreaterThan(1 - 1e-7);
const near = (a: V3, b: V3) => a.forEach((v, i) => expect(v).toBeCloseTo(b[i], 8));
const SOME = [-180, -135, -90.01, -90, -89.99, -37.5, 0, 12.34, 45, 89.99, 90, 90.01, 120, 179.99, 180];

describe("angles", () => {
  it("turns about X, then Y, then Z", () => {
    near(rotated(turnOfAngles([90, 0, 90]), [0, 1, 0]), [0, 0, 1]);
    near(rotated(turnOfAngles([0, 90, 90]), [0, 0, 1]), [0, 1, 0]);
  });

  it("is wrapped, tidied and never -0", () => {
    expect([wrapped(-180), wrapped(540), wrapped(-190)]).toEqual([180, 180, 170]);
    expect([tidyAngle(-179.999), tidyAngle(359.999), tidyAngle(12.3449)]).toEqual([180, 0, 12.34]);
    expect(Object.is(tidyAngle(-0.001), 0)).toBe(true);
  });

  it("keeps a typed Y of 120", () => {
    expect(anglesOfTurn(turnOfAngles([0, 120, 0]), [0, 120, 0])).toEqual([0, 120, 0]);
  });

  it("says the same turn after a round trip, and the same numbers where they were the previous ones", () => {
    for (const x of SOME)
      for (const y of SOME)
        for (const z of SOME) {
          const a: Angles = [x, y, z];
          const q = turnOfAngles(a);
          const back = anglesOfTurn(q, a);
          same(turnOfAngles(back), q);
          expect(back).toEqual([tidyAngle(x), tidyAngle(y), tidyAngle(z)]);
          same(turnOfAngles(anglesOfTurn(q)), q);
        }
  });

  it("keeps the previous X with Y at a quarter turn either way", () => {
    expect(anglesOfTurn(turnOfAngles([10, 90, 50]), [30, 90, 0])).toEqual([30, 90, 70]);
    expect(anglesOfTurn(turnOfAngles([10, -90, 50]), [30, -90, 0])).toEqual([30, -90, 30]);
  });
});

describe("a part's placing", () => {
  const STOOD: Record<Up, (p: V3) => V3> = {
    "+z": ([x, y, z]) => [x, y, z],
    "-z": ([x, y, z]) => [x, -y, -z],
    "+y": ([x, y, z]) => [x, -z, y],
    "-y": ([x, y, z]) => [x, z, -y],
    "+x": ([x, y, z]) => [-z, y, x],
    "-x": ([x, y, z]) => [z, y, -x],
  };

  it("stands every side as the core does, then turns", () => {
    for (const up of Object.keys(STOOD) as Up[])
      for (const turn of [0, 30, 90, 180, 270]) {
        const p: V3 = [1, 2, 3];
        const want = rotated(axisTurn("z", turn), STOOD[up](p));
        near(rotated(turnOfPlacing({ up, turn }), p), want);
        near(rotated(turnOfAngles(anglesOfPlacing({ up, turn })), p), want);
      }
  });

  it("tilts after standing and before turning", () => {
    expect(anglesOfPlacing({ up: "+z", tilt: [20, 30], turn: 40 })).toEqual([20, 30, 40]);
    expect(anglesOfPlacing({ up: "+z" })).toEqual([0, 0, 0]);
    expect(anglesOfPlacing({ up: "-z" })).toEqual([180, 0, 0]);
  });
});

describe("a drag's steps", () => {
  it("goes by whole degrees and catches near every 45", () => {
    expect(dragStep("z", [0, 0, 0], 20.4).turn).toBe(20);
    expect(dragStep("z", [0, 0, 0], 43).turn).toBe(45);
    expect(dragStep("z", [0, 0, 0], 41.9).turn).toBe(42);
    expect(dragStep("z", [0, 0, 10.5], 33).angles).toEqual([0, 0, 45]);
  });

  it("goes by 15 with Shift, free with Ctrl, and not at all for a tremble", () => {
    expect(dragStep("z", [0, 0, 0], 23, { shift: true, ctrl: true }).turn).toBe(30);
    expect(dragStep("z", [0, 0, 0], 44.37, { ctrl: true }).turn).toBe(44.37);
    expect(dragStep("z", [0, 0, 10.5], 0.3)).toEqual({ turn: 0, angles: [0, 0, 10.5], exact: [0, 0, 10.5] });
  });

  it("changes Z at Y = 90", () => {
    expect(dragStep("z", [0, 90, 0], 30).angles).toEqual([0, 90, 30]);
  });

  it("counts on the field where the ring changes it alone", () => {
    expect(dragStep("y", [20, 10.5, 0], 34).angles).toEqual([20, 45, 0]);
    expect(dragStep("x", [10.5, 0, 0], 34).angles).toEqual([45, 0, 0]);
  });

  it("counts on the turn itself where other fields change, and the angles say that turn", () => {
    for (const axis of ["x", "y"] as const) {
      const was: Angles = [20, 30, 40];
      const { turn, angles } = dragStep(axis, was, 44);
      expect(turn).toBe(45);
      expect(alike(turnOfAngles(angles), turnedBy(turnOfAngles(was), axisTurn(axis, 45)))).toBeGreaterThan(1 - 1e-7);
    }
  });
});

describe("the handles", () => {
  const views: V3[] = [[0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, -0.77, 0.64], [0.6, 0, 0.8], [0.58, -0.58, 0.57]];

  it("lie square to their axes and apart from one another from any view", () => {
    for (const view of views) {
      const points = AXES.map((axis, i) => {
        const { point, tangent } = handleAt(ringFrame(axis, view), 0);
        expect(point[i]).toBeCloseTo(0, 8);
        expect(Math.hypot(...point)).toBeCloseTo(1, 8);
        near(tangent, rotated(axisTurn(axis, 90), point));
        return point;
      });
      // Apart as seen: the part of their difference that lies across the view.
      for (const [a, b] of [[0, 1], [0, 2], [1, 2]]) {
        const d: V3 = [points[a][0] - points[b][0], points[a][1] - points[b][1], points[a][2] - points[b][2]];
        const toward = d[0] * view[0] + d[1] * view[1] + d[2] * view[2];
        expect(Math.hypot(d[0] - toward * view[0], d[1] - toward * view[1], d[2] - toward * view[2])).toBeGreaterThan(0.3);
      }
    }
  });

  it("go round the ring by the degrees given", () => {
    const frame = ringFrame("z", [0, -0.77, 0.64]);
    near(handleAt(frame, 0).point, [0, -1, 0]);
    near(handleAt(frame, 90).point, [1, 0, 0]);
  });
});

describe("dragging", () => {
  const frame = { b: [1, 0, 0] as V3, c: [0, 1, 0] as V3 };
  const down = (x: number, y: number) => ({ origin: [x, y, 100] as V3, direction: [0, 0, -1] as V3 });

  it("tells edge on from face on", () => {
    expect([seenEdgeOn("z", [0, 0, 1]), seenEdgeOn("x", [0, 0, 1])]).toEqual([false, true]);
  });

  it("reads the angle in the ring's plane", () => {
    expect(ringAngle(down(5, 7), "z", frame, [5, 2, 3])).toBeCloseTo(90, 8);
    expect(ringAngle(down(5, 2), "z", frame, [5, 2, 3])).toBeNull();
    expect(ringAngle({ origin: [0, 0, 1], direction: [1, 0, 0] }, "z", frame, [0, 0, 0])).toBeNull();
    expect(ringAngle({ origin: [1, 0, 1], direction: [0, 0, 1] }, "z", frame, [0, 0, 0])).toBeNull();
  });

  it("adds up several turns across 180", () => {
    let drag = startDrag({ edge: false, pointer: [0, 0], perRadian: [0, 0], angle: 0 });
    for (let at = 50; at <= 500; at += 50) drag = dragTo(drag, [0, 0], wrapped(at));
    expect(drag.raw).toBeCloseTo(500, 8);
    drag = dragTo(drag, [0, 0], null);
    expect(dragTo(drag, [0, 0], wrapped(-20)).raw).toBeCloseTo(-20 + 360, 8);
  });

  it("follows the handle's line on the screen when edge on", () => {
    const drag = startDrag({ edge: true, pointer: [10, 10], perRadian: [100, 0], angle: null });
    expect(dragTo(drag, [10 + 100 * Math.PI, 60], null).raw).toBeCloseTo(180, 8);
    const still = startDrag({ edge: true, pointer: [0, 0], perRadian: [0, 0], angle: null });
    expect(dragTo(still, [5, 5], null).raw).toBe(0);
  });
});

describe("sitting on a face", () => {
  it("takes the normal straight down by the shortest turn", () => {
    const normals: V3[] = [[0, 0, 1], [0, 0, -1], [1e-7, 0, 1], [0, -1e-4, 1], [1e-7, 0, -1], [1, 0, 0], [0, 1, 0], [0.3, -0.4, 0.8], [-2, 1, -3]];
    for (const n of normals) {
      const length = Math.hypot(...n);
      const q = sitTurn(n);
      expect(Math.hypot(...q)).toBeCloseTo(1, 10);
      const turned = rotated(q, [n[0] / length, n[1] / length, n[2] / length]);
      expect(turned[2]).toBeLessThan(-1 + 1e-8);
      expect(2 * Math.acos(Math.min(1, Math.abs(q[3])))).toBeCloseTo(Math.acos(-n[2] / length), 4);
    }
  });

  it("serves to turn a point about a pivot", () => {
    near(about(sitTurn([1, 0, 0]), [1, 1, 1], [2, 1, 1]), [1, 1, 0]);
  });
});
