// A ball end mill and a tapered ball on the page: the rules a contour holds them to, and the sums of their groove, which are the
// core's (`cutting_width_at`, `depth_for_width` and the reach in build.rs) done again where the page cannot ask.
import { describe, expect, it } from "vitest";
import type { ContourOp, Tool } from "../core/types";
import { edgeHeld } from "../model/rowWarnings";
import { stripWide } from "../model/sideView";
import { DEFAULT_SETUP, CUTTING_KINDS, TOOL_KIND_LABELS, blankTool, contourAsSaid, contourSettingsProblem, contourWithTool, describeTool, grooveDepth, grooveReach, grooveWidth, isGroover, missingFor, newStep, toolSize } from "./model";

const ball = { id: "b", name: "Ø3 Ball", kind: "ball_end", diameter: 3, shankDiameter: 3, cutting: [] } as unknown as Tool;
// The core's own example for the wasm test: a 1 mm ball under a 10.4° taper, 3.175 mm at the top.
const tapered = { id: "t", name: "R0.5 Tapered", kind: "tapered_ball", diameter: 3.175, tipDiameter: 1, tipAngle: 10.4, shankDiameter: 3.175, cutting: [] } as unknown as Tool;
const endMill = { id: "m", name: "End mill", kind: "flat_end", diameter: 3, shankDiameter: 3, cutting: [] } as unknown as Tool;
const vbit = { id: "v", name: "V", kind: "v_bit", diameter: 6, tipAngle: 60, tipDiameter: 0.1, shankDiameter: 6, cutting: [] } as unknown as Tool;

describe("the groove of a ball", () => {
  it("is as wide as the core says: a ball end mill by its circle, down to its radius, then its whole width", () => {
    expect(grooveWidth(ball, 0.2)).toBeCloseTo(2 * Math.sqrt(0.2 * 2.8), 12);
    expect(grooveWidth(ball, 1.5)).toBeCloseTo(3, 12);
    expect(grooveWidth(ball, 4)).toBe(3);
    expect(grooveWidth(ball, 0)).toBe(0);
    expect(grooveWidth(ball, -1)).toBe(0);
  });

  it("is a tapered ball's by its ball first, then along its cone, never past its diameter", () => {
    expect(grooveWidth(tapered, 0.2)).toBeCloseTo(0.8, 12);
    // At the ball's top the cone takes over: a 5.2 degree half angle, 1/tan per mm of radius.
    const half = (10.4 / 2) * (Math.PI / 180);
    const tip = 0.5 * Math.cos(half);
    const joint = (tip * tip) / (0.5 + Math.sqrt(0.25 - tip * tip));
    expect(grooveWidth(tapered, joint)).toBeCloseTo(2 * tip, 9);
    expect(grooveWidth(tapered, joint + 1)).toBeCloseTo(2 * (tip + 1 * Math.tan(half)), 9);
    expect(grooveWidth(tapered, 50)).toBe(3.175);
  });

  it("goes back from a width to the depth that cuts it, and 0 for a width the tool does not cut", () => {
    for (const bit of [ball, tapered]) for (const depth of [0.05, 0.2, 0.4]) expect(grooveDepth(bit, grooveWidth(bit, depth))).toBeCloseTo(depth, 9);
    expect(grooveDepth(ball, 3.5)).toBe(0);
    expect(grooveDepth(tapered, 4)).toBe(0);
    expect(grooveDepth(ball, 0)).toBe(0);
  });

  it("reaches as far as the flutes, or for a tapered ball with none as high as its taper", () => {
    expect(grooveReach(ball)).toBe(Infinity);
    expect(grooveReach({ ...ball, fluteLength: 9 } as Tool)).toBe(9);
    expect(grooveReach({ ...tapered, fluteLength: 6 } as Tool)).toBe(6);
    const taper = grooveReach(tapered);
    expect(taper).toBeGreaterThan(5);
    expect(taper).toBeLessThan(Infinity);
    // The cone rises 1/tan(half) per mm of radius past the joint: the sum agrees with the width it ends at.
    expect(grooveWidth(tapered, taper)).toBeCloseTo(3.175, 9);
    expect(grooveReach(vbit)).toBeCloseTo((3 - 0.05) / Math.tan(Math.PI / 6), 9);
  });

  it("is the strip a contour draws: a ball as wide as it cuts there", () => {
    expect(stripWide(ball, 0.2)).toBeCloseTo(2 * Math.sqrt(0.2 * 2.8), 12);
    expect(stripWide(tapered, 0.2)).toBeCloseTo(0.8, 12);
    expect(stripWide(endMill, 5)).toBe(3);
  });
});

describe("a contour with a ball", () => {
  const through = { type: "contour", toolId: null, depth: null, tabs: true, side: "outside" } as unknown as ContourOp;

  it("is a groove, as a V-bit's is: a depth and no tabs, in words that name the tool", () => {
    expect(["v_bit", "ball_end", "tapered_ball", "flat_end", "drill"].map((kind) => isGroover({ kind } as Tool))).toEqual([true, true, true, false, false]);
    expect(contourSettingsProblem({ depth: null, tabs: false }, ball)).toBe("depth must be a number for a ball end mill, which does not cut through the stock.");
    expect(contourSettingsProblem({ depth: 1, tabs: true }, tapered)).toBe("tabs must be false for a tapered ball, which leaves none.");
    expect(contourSettingsProblem({ depth: null, tabs: false, fromModel: {} }, tapered)).toBeNull();
    expect(contourSettingsProblem({ depth: 1, tabs: false }, ball)).toBeNull();
    expect(contourSettingsProblem({ depth: null, tabs: true }, endMill)).toBeNull();
  });

  it("is given a depth and no tabs when a ball is chosen for it: 1 mm, or what the bit reaches, or half the stock", () => {
    expect(contourWithTool(through, ball, "b", 10)).toEqual({ toolId: "b", depth: 1, tabs: false });
    expect(contourWithTool(through, { ...ball, fluteLength: 0.6 } as Tool, "b", 10)).toEqual({ toolId: "b", depth: 0.6, tabs: false });
    expect(contourWithTool(through, tapered, "t", 1.5)).toEqual({ toolId: "t", depth: 0.75, tabs: false });
    expect(contourWithTool({ ...through, depth: 2.5 } as ContourOp, tapered, "t", 10)).toEqual({ toolId: "t", depth: 2.5, tabs: false });
    expect(contourWithTool(through, endMill, "m", 10)).toEqual({ toolId: "m" });
    expect(contourAsSaid(through, ball, ["toolId"], 10)).toMatchObject({ depth: 1, tabs: false });
    expect(contourAsSaid(through, ball, ["toolId", "depth"], 10)).toMatchObject({ depth: null, tabs: false });
  });

  it("asks for a tool in the words of the core", () => {
    const step = newStep("contour", [1], [], DEFAULT_SETUP);
    expect(missingFor(step)).toBe("Choose an end mill, a ball end mill, a tapered ball or a V-bit first.");
  });

  it("is held to its flutes where they are known, as an end mill's contour is", () => {
    expect(edgeHeld("contour", { kind: "ball_end", fluteLength: 9 })).toBe(9);
    expect(edgeHeld("contour", { kind: "tapered_ball", fluteLength: 12 })).toBe(12);
    expect(edgeHeld("contour", { kind: "tapered_ball" })).toBeNull();
    // No other step is held so by a ball: it takes none.
    expect(edgeHeld("pocket", { kind: "ball_end", fluteLength: 9 })).toBeNull();
    expect(edgeHeld("drill", { kind: "tapered_ball", fluteLength: 9 })).toBeNull();
  });
});

describe("a tapered ball in the tool list", () => {
  it("is a kind with a name, a size and a blank tool the core would take", () => {
    expect(TOOL_KIND_LABELS.tapered_ball).toBe("Tapered ball");
    expect(CUTTING_KINDS).toContain("tapered_ball");
    expect(CUTTING_KINDS).toContain("ball_end");
    const blank = blankTool("tapered_ball");
    expect(blank).toMatchObject({ kind: "tapered_ball", diameter: 3.175, tipDiameter: 0.5, tipAngle: 30 });
    expect(toolSize({ ...blank, name: "x" })).toBe("R0.25 30° Ø3.175");
    expect(toolSize(ball)).toBe("Ø3 ball");
    expect(describeTool(tapered)).toBe("Tapered ball, Ø3.175 mm");
  });
});
