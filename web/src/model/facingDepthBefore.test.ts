import { describe, expect, it } from "vitest";
import type { Design, PlacedModel, Project, Step } from "../core/types";
import { DEFAULT_FACING_DEPTH, newProject } from "../state/model";
import { facingDepthBeforeTurn } from "./facingDepthBefore";

/** In a bar 120 × 80 × 40 a part 15 high, 30 deep, its front 10 in: a facing goes 25 down to it as first laid, and 10 with the back face up. */
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "1.step", up: "+z", at: [10, 10], size: [40, 30, 15] };
const design: Design = { sourceName: "", width: 120, height: 80, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [], models: [part] };
const turn = (to: number, suppressed?: boolean): Step => ({ id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to }, suppressed });
const facing = (depth: number): Step => ({ id: "f", name: "Facing", material: "hardwood", regionIds: [], task: { type: "facing", above: 0, depth, margin: 0, pattern: "raster", toolId: null } });

function told(depth: number, above: Step[], how: { held?: "axis" | "bed"; models?: PlacedModel[] } = {}) {
  const made = newProject("Bar");
  const step = facing(depth);
  const project: Project = {
    ...made,
    base: { ...made.base, thickness: 40, held: how.held ?? "axis" },
    design: { ...design, models: how.models ?? [part] },
    steps: [...above, step],
  };
  return facingDepthBeforeTurn(project, step, DEFAULT_FACING_DEPTH);
}

describe("a facing's depth from before a turn", () => {
  it("is told with a quarter turn above", () => {
    expect(told(25, [turn(90)])).toBe(true);
  });
  it("is told with a slant above, where no part gives a depth", () => {
    expect(told(25, [turn(30)])).toBe(true);
  });
  it("is told between two turns, from the lie of the one before", () => {
    expect(told(25, [turn(90), { ...turn(30), id: "u" }])).toBe(true);
  });
  it("is not told with the turn deleted or suppressed", () => {
    expect(told(25, [])).toBe(false);
    expect(told(25, [turn(90, true)])).toBe(false);
  });
  it("is not told where the bar is turned back, and the part gives the depth again", () => {
    expect(told(25, [turn(90), { ...turn(0), id: "u" }])).toBe(false);
  });
  it("says nothing of the usual depth, of another typed, without a part, or on the bed", () => {
    expect(told(DEFAULT_FACING_DEPTH, [turn(90)])).toBe(false);
    expect(told(7, [turn(90)])).toBe(false);
    expect(told(25, [turn(90)], { models: [] })).toBe(false);
    expect(told(25, [turn(90)], { held: "bed" })).toBe(false);
  });
  it("says nothing of a facing that starts below or above the surface", () => {
    const made = newProject("Bar");
    const below: Step = { ...facing(25), task: { ...(facing(25).task as Extract<Step["task"], { type: "facing" }>), startDepth: 2 } };
    expect(facingDepthBeforeTurn({ base: { ...made.base, thickness: 40, held: "axis" }, design, steps: [turn(90), below] }, below, DEFAULT_FACING_DEPTH)).toBe(false);
  });
});
