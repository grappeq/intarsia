import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { Design } from "../core/types";
import { newProject } from "../state/model";
import { ghostLooks, ghostOf, ghostSays } from "./madeGhost";

const design: Design = { sourceName: "", width: 100, height: 60, scale: 1, mirror: false, regions: [] };
const project = (held?: "axis") => {
  const one = newProject();
  return { ...one, design, base: { ...one.base, thickness: 20, held } };
};

describe("where a shape would go", () => {
  it("is nowhere for sizes that are none", () => {
    expect(ghostOf({ kind: "cuboid", width: NaN, height: 30, tall: 20 }, project())).toBeNull();
    expect(ghostSays(null, 20)).toEqual([]);
    expect(ghostLooks(null)).toBe("none");
  });

  it("says nothing of a shape that fits, and of one too tall that it does not", () => {
    const fits = ghostOf({ kind: "cuboid", width: 40, height: 30, tall: 20 }, project())!;
    expect(ghostSays(fits, 20)).toEqual([]);
    const tall = ghostOf({ kind: "cuboid", width: 40, height: 30, tall: 30 }, project())!;
    expect(ghostSays(tall, 20)).toEqual(["30 mm tall, the stock is 20 mm thick: it does not fit."]);
    expect(ghostLooks(tall)).not.toBe(ghostLooks(fits));
  });

  it("lies a cylinder along the bar on the 4th axis and measures it across", () => {
    const ghost = ghostOf({ kind: "cylinder", diameter: 25, tall: 40 }, project("axis"))!;
    expect([ghost.round, ghost.lying, ghost.placed.size]).toEqual([true, true, [40, 25, 25]]);
    expect(ghostSays(ghost, 20)).toEqual(["25 mm across, the stock is 20 mm thick: it does not fit."]);
    const standing = ghostOf({ kind: "cylinder", diameter: 25, tall: 40 }, project())!;
    expect([standing.lying, standing.placed.size]).toEqual([false, [25, 25, 40]]);
  });

  it("says that it comes over others, and nothing of others it is clear of or on an empty stock", () => {
    const wide = { kind: "cuboid", width: 200, height: 30, tall: 10 } as const;
    expect(ghostSays(ghostOf(wide, project()), 20)).toEqual([]);
    const with10 = (high: number) => ({ ...design, regions: [{ id: 0, outer: [[0, 0], [10, 0], [10, high]] as [number, number][], holes: [] }] });
    // The wide one comes at Y 15 to 45.
    expect(ghostSays(ghostOf(wide, { ...project(), design: with10(10) }), 20)).toEqual([]);
    const taken = with10(20);
    expect(ghostSays(ghostOf(wide, { ...project(), design: taken }), 20)).toEqual(["No room beside the others: it comes in the middle, over what is there."]);
  });
});
