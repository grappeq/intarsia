// A Shift-drag box over a bevel's band: with a pocket down to the part open it takes the slope of the bevel's faces, not the bevel; with a
// chamfer open it takes the bevel.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, Step } from "../core/types";
import { newProject, newStep } from "../state/model";
import { boxIntoStep } from "./boxPick";
import { withTie } from "./tie";

const setup = newProject().setup;
const EDGE = 3;
const SLOPE = 4;
const rim = (): [number, number][] => [[0, 0], [60, 0], [60, 40], [0, 40]];
const design = (): Design => ({
  sourceName: "", width: 100, height: 60, scale: 1, mirror: false,
  regions: [
    { id: 1, outer: rim(), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: [] } },
    { id: EDGE, outer: rim(), holes: [], feature: { model: 1, key: "edge@front", kind: "edge", floor: 4, top: 6, edge: { side: "outside", width: 2, angle: 45 } } },
    { id: SLOPE, outer: rim(), holes: [], feature: { model: 1, key: "surface@bevel", kind: "surface", floor: 4, top: 6 } },
  ] as DesignRegion[],
  models: [{ id: 1, fingerprint: "a".repeat(64), name: "plate.step", up: "+z", at: [0, 0], size: [60, 40, 8] }],
});
const owners = new Map();
const open = (type: "pocket" | "chamfer", tie: object): Step => withTie({ ...newStep(type, [], [], setup), id: "s" }, tie);

describe("a box over a bevel's band", () => {
  it("takes the slope, not the bevel, with a pocket down to the part open", () => {
    const out = boxIntoStep(open("pocket", { toModel: {} }), design(), [EDGE, SLOPE], owners);
    expect(out.step.regionIds).toEqual([SLOPE]);
  });

  it("takes the bevel with a chamfer open", () => {
    const out = boxIntoStep(open("chamfer", {}), design(), [EDGE, SLOPE], owners);
    expect(out.step.regionIds).toContain(EDGE);
    expect(out.step.regionIds).not.toContain(SLOPE);
  });
});
