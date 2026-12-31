import { describe, expect, it } from "vitest";
import type { DrawnThread } from "../core/types";
import { threadTriangles } from "./threadSurface";

const THREAD: DrawnThread = { at: [0, 0, 0], grooves: [0], from: 10, to: 20, lead: 1, pitch: 1, starts: 1, hand: "right", root: 4.8, crest: 6, name: "M6×1" };
/** Where the axis lies across the bar. */
const AXIS: [number, number] = [50, 40];

/** A triangle by its places along the bar and from the axis, at an angle of each. */
const tri = (...points: [number, number, number][]) => points.flatMap(([x, r, a]) => [x, AXIS[0] + r * Math.cos(a), AXIS[1] + r * Math.sin(a)]);
const mesh = (...triangles: number[][]) => ({ triangles: new Float32Array(triangles.flat()), at: [0, 0, 0] as [number, number, number] });

/** The part's low end at x 0, set by a triangle of the shaft far from the thread. */
const SHAFT = tri([0, 4, 0], [5, 4, 0.1], [0, 4, 0.2]);

describe("the triangles of a drawn thread", () => {
  it("are its grooves and the crests between them, and not the shaft, the ends or a relief groove beside it", () => {
    const groove = tri([10.2, 2.4, 0], [10.6, 2.9, 0.1], [10.4, 2.5, 0.2]);
    const crest = tri([11, 3, 0], [11.12, 3, 0.1], [11.06, 3, 0.2]);
    const shoulder = tri([10, 2.5, 0], [10, 3, 1], [10, 2.8, 2]);
    const relief = tri([10.5, 2, 0], [11, 2, 0.1], [11, 2, 0.2]);
    const past = tri([20.5, 3, 0], [21, 3, 0.1], [21, 3, 0.2]);
    const collar = tri([12, 5, 0], [13, 5, 0.1], [13, 5, 0.2]);
    const long = tri([15, 3, 0], [30, 3, 0.1], [30, 3, 0.2]);
    const of = threadTriangles(mesh(SHAFT, groove, crest, shoulder, relief, past, collar, long), [0, 1], [THREAD], AXIS);
    expect([...of]).toEqual([0, 1, 1, 0, 0, 0, 0, 0]);
  });

  it("counts the place of the mesh in the stock, and from the part's low end", () => {
    const at: [number, number, number] = [7, 3, 2];
    const moved = (t: number[]) => t.map((v, i) => v - at[i % 3]);
    const crest = tri([11, 3, 0], [11.12, 3, 0.1], [11.06, 3, 0.2]).map((v, i) => (i % 3 === 0 ? v + 30 : v));
    const shaft = SHAFT.map((v, i) => (i % 3 === 0 ? v + 30 : v));
    expect([...threadTriangles({ ...mesh(moved(shaft), moved(crest)), at }, [], [THREAD], AXIS)]).toEqual([0, 1]);
  });

  it("is of the thread it lies on, where a part has two", () => {
    const second: DrawnThread = { ...THREAD, grooves: [1], from: 30, to: 40 };
    const crest = tri([31, 3, 0], [31.1, 3, 0.1], [31, 3, 0.2]);
    expect([...threadTriangles(mesh(SHAFT, crest), [0, 0], [THREAD, second], AXIS)]).toEqual([0, 2]);
    expect([...threadTriangles(mesh(SHAFT, crest), [], [], AXIS)]).toEqual([0, 0]);
  });
});
