import { describe, expect, it } from "vitest";
import { turnedInList, turnedOf } from "./barAngles";

const path = new Float32Array(18);
const angles = new Float32Array([0, 90, 90, 450]);

describe("the angles beside a path", () => {
  it("are passed on, two a piece", () => {
    expect(turnedOf(angles, path).turned).toBe(angles);
    const asked: number[] = [];
    expect(turnedInList({ turned: (step) => (asked.push(step), angles) }, 3, path).turned).toBe(angles);
    expect(asked).toEqual([3]);
  });

  it("are left out where the bar does not turn, and by a core that has none", () => {
    for (const none of [turnedOf(new Float32Array(0), path), turnedOf(undefined, path), turnedInList({}, 0, path), turnedInList({ turned: () => new Float32Array(0) }, 0, path)]) {
      expect("turned" in none).toBe(false);
    }
  });

  it("are left out where they are not two a piece", () => {
    expect(turnedOf(new Float32Array(6), path)).toEqual({});
  });
});
