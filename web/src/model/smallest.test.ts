import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { SMALLEST_SAID, SMALLEST_SAID_RANGE, smallestSaid, usableSmallest, withSmallestSaid } from "./smallest";

const project = (check?: Project["check"]) => ({ id: "p", name: "P", design: null, steps: [], ...(check ? { check } : {}) }) as unknown as Project;

describe("the smallest difference said", () => {
  it("is the core's 0.05 mm, from 0.01 to 1 mm", () => {
    expect(SMALLEST_SAID).toBe(0.05);
    expect(SMALLEST_SAID_RANGE).toEqual([0.01, 1]);
  });

  it("is the project's own where it is a number the core takes, else the usual", () => {
    expect(smallestSaid(project())).toBe(0.05);
    expect(smallestSaid(project({}))).toBe(0.05);
    expect(smallestSaid(project({ smallest: 0.2 }))).toBe(0.2);
    for (const bad of [0, 0.009, 1.01, -1, NaN, Infinity, null, "0.2"]) expect(smallestSaid(project({ smallest: bad as number })), String(bad)).toBe(0.05);
  });

  it("takes the ends of its range and refuses what is outside, as the core does", () => {
    expect(usableSmallest(0.01)).toBe(true);
    expect(usableSmallest(1)).toBe(true);
    for (const bad of [0.0099, 1.0001, 0, NaN, undefined, "1"]) expect(usableSmallest(bad), String(bad)).toBe(false);
  });
});

describe("saying a smallest difference in the project", () => {
  it("writes it as check.smallest", () => {
    expect(withSmallestSaid(project(), 0.2).check).toEqual({ smallest: 0.2 });
  });

  it("leaves the usual out of the project, and a check with nothing in it", () => {
    const set = withSmallestSaid(project(), 0.2);
    const back = withSmallestSaid(set, 0.05);
    expect(back).not.toHaveProperty("check");
    expect(JSON.stringify(back)).not.toContain("smallest");
    expect(withSmallestSaid({ ...set, check: { smallest: 0.2, other: 1 } as never }, 0.05).check).toEqual({ other: 1 });
  });

  it("gives the same project where nothing changes, and where the core would refuse the number", () => {
    const set = withSmallestSaid(project(), 0.2);
    expect(withSmallestSaid(set, 0.2)).toBe(set);
    const plain = project();
    expect(withSmallestSaid(plain, 0.05)).toBe(plain);
    for (const bad of [0.005, 2, NaN, -0.1]) expect(withSmallestSaid(plain, bad)).toBe(plain);
  });

  it("cleans out a stored number the core would refuse, and an empty check, when the field is next committed, the usual one too", () => {
    const stray = (smallest: unknown) => ({ ...project(), check: { smallest } }) as unknown as Project;
    for (const bad of [0.001, 5, NaN, "x", null]) {
      const out = withSmallestSaid(stray(bad), 0.2);
      expect(out.check, String(bad)).toEqual({ smallest: 0.2 });
    }
    // The usual one, stored: it is left out now.
    expect(withSmallestSaid(stray(0.05), 0.05)).not.toHaveProperty("check");
    expect(withSmallestSaid(stray(0.001), 0.05)).not.toHaveProperty("check");
    // An empty check goes.
    const empty = { ...project(), check: {} } as Project;
    expect(withSmallestSaid(empty, 0.05)).not.toHaveProperty("check");
    expect(withSmallestSaid(empty, 0.3).check).toEqual({ smallest: 0.3 });
  });

  it("is a change of the project, not of the one it was made from", () => {
    const plain = project();
    withSmallestSaid(plain, 0.3);
    expect(plain).not.toHaveProperty("check");
  });
});
