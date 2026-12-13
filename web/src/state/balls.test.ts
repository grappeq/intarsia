// A ball end mill on the page: the rules a contour holds them to, and the sums of their groove, which are the
// core's (`cutting_width_at`, `depth_for_width` and the reach in build.rs) done again where the page cannot ask.
import { describe, expect, it } from "vitest";
import type { ContourOp, Tool } from "../core/types";
import { edgeHeld } from "../model/rowWarnings";
import { stripWide } from "../model/sideView";
import { DEFAULT_SETUP, CUTTING_KINDS, TOOL_KIND_LABELS, contourAsSaid, contourSettingsProblem, contourWithTool, grooveDepth, grooveReach, lineWidthRule, grooveWidth, grooverName, grooverNoun, isGroover, missingFor, newStep, sentenceCase, toolSize } from "./model";

const ball = { id: "b", name: "Ø3 Ball", kind: "ball_end", diameter: 3, shankDiameter: 3, cutting: [] } as unknown as Tool;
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

  it("goes back from a width to the depth that cuts it, and 0 for a width the tool does not cut", () => {
    for (const depth of [0.05, 0.2, 0.4, 1.2]) expect(grooveDepth(ball, grooveWidth(ball, depth))).toBeCloseTo(depth, 9);
    expect(grooveDepth(ball, 3.5)).toBe(0);
    expect(grooveDepth(ball, 0)).toBe(0);
  });

  it("reaches as far as the flutes, and without limit where they are not known", () => {
    expect(grooveReach(ball)).toBe(Infinity);
    expect(grooveReach({ ...ball, fluteLength: 9 } as Tool)).toBe(9);
    expect(grooveReach(vbit)).toBeCloseTo((3 - 0.05) / Math.tan(Math.PI / 6), 9);
  });

  it("is the strip a contour draws: a ball as wide as it cuts there", () => {
    expect(stripWide(ball, 0.2)).toBeCloseTo(2 * Math.sqrt(0.2 * 2.8), 12);
    expect(stripWide(endMill, 5)).toBe(3);
  });
});

describe("a contour with a ball", () => {
  const through = { type: "contour", toolId: null, depth: null, tabs: true, side: "outside" } as unknown as ContourOp;

  it("is a groove, as a V-bit's is: a depth and no tabs, in words that name the tool", () => {
    expect(["v_bit", "ball_end", "flat_end", "drill"].map((kind) => isGroover({ kind } as Tool))).toEqual([true, true, false, false]);
    expect(contourSettingsProblem({ depth: null, tabs: false }, ball)).toBe("depth must be a number for a ball end mill, which does not cut through the stock.");
    expect(contourSettingsProblem({ depth: 1, tabs: true }, ball)).toBe("tabs must be false for a ball end mill, which leaves none.");
    expect(contourSettingsProblem({ depth: null, tabs: false, fromModel: {} }, ball)).toBeNull();
    expect(contourSettingsProblem({ depth: 1, tabs: false }, ball)).toBeNull();
    expect(contourSettingsProblem({ depth: null, tabs: true }, endMill)).toBeNull();
  });

  it("is given a depth and no tabs when a ball is chosen for it: 1 mm, or what the bit reaches, or half the stock", () => {
    expect(contourWithTool(through, ball, "b", 10)).toEqual({ toolId: "b", depth: 1, tabs: false });
    expect(contourWithTool(through, { ...ball, fluteLength: 0.6 } as Tool, "b", 10)).toEqual({ toolId: "b", depth: 0.6, tabs: false });
    expect(contourWithTool(through, ball, "b", 1.5)).toEqual({ toolId: "b", depth: 0.75, tabs: false });
    expect(contourWithTool({ ...through, depth: 2.5 } as ContourOp, ball, "b", 10)).toEqual({ toolId: "b", depth: 2.5, tabs: false });
    expect(contourWithTool(through, endMill, "m", 10)).toEqual({ toolId: "m" });
    expect(contourAsSaid(through, ball, ["toolId"], 10)).toMatchObject({ depth: 1, tabs: false });
    expect(contourAsSaid(through, ball, ["toolId", "depth"], 10)).toMatchObject({ depth: null, tabs: false });
  });

  it("asks for a tool in the words of the core", () => {
    const step = newStep("contour", [1], [], DEFAULT_SETUP);
    expect(missingFor(step)).toBe("Choose an end mill, a ball end mill or a V-bit first.");
  });

  it("is held to its flutes where they are known, as an end mill's contour is", () => {
    expect(edgeHeld("contour", { kind: "ball_end", fluteLength: 9 })).toBe(9);
    expect(edgeHeld("contour", { kind: "ball_end" })).toBeNull();
    // No other step is held so by a ball: it takes none.
    expect(edgeHeld("pocket", { kind: "ball_end", fluteLength: 9 })).toBeNull();
    expect(edgeHeld("drill", { kind: "ball_end", fluteLength: 9 })).toBeNull();
  });
});

describe("a ball end mill in the tool list", () => {
  it("is a kind the app cuts with, by its name and size", () => {
    expect(TOOL_KIND_LABELS.ball_end).toBe("Ball end mill");
    expect(CUTTING_KINDS).toContain("ball_end");
    expect(toolSize(ball)).toBe("Ø3 ball");
  });
});

describe("what a contour's groove bit is called on the screen", () => {
  it("is a noun, a phrase and a sentence's start, for each of the two kinds", () => {
    const [v, ball] = [{ kind: "v_bit" }, { kind: "ball_end" }] as const;
    expect([grooverName(v), grooverName(ball)]).toEqual(["a V-bit", "a ball end mill"]);
    expect([grooverNoun(v), grooverNoun(ball)]).toEqual(["V-bit", "ball end mill"]);
    expect([sentenceCase(grooverName(v)), sentenceCase(grooverName(ball))]).toEqual(["A V-bit", "A ball end mill"]);
    expect([sentenceCase(grooverNoun(ball)), sentenceCase("")]).toEqual(["Ball end mill", ""]);
  });
});

describe("typing a Line width", () => {
  it("sets the depth for a width the bit cuts, and says nothing is held", () => {
    expect(lineWidthRule(ball, 2)).toEqual({ depth: grooveDepth(ball, 2) });
    expect(lineWidthRule(ball, 3)).toEqual({ depth: grooveDepth(ball, 3) });
    expect(lineWidthRule(ball, 3).held).toBeUndefined();
  });

  it("holds a width wider than the ball to its diameter, at its radius deep", () => {
    expect(lineWidthRule(ball, 4)).toEqual({ depth: 1.5, held: 3 });
    expect(grooveWidth(ball, lineWidthRule(ball, 4).depth as number)).toBe(3);
  });

  it("changes nothing for a V-bit's width below its tip, and follows the cone otherwise", () => {
    expect(lineWidthRule(vbit, 0.05)).toEqual({ depth: null });
    expect(lineWidthRule(vbit, 10).held).toBeUndefined();
    expect(lineWidthRule(vbit, 10).depth).toBeCloseTo(grooveDepth(vbit, 10), 12);
  });
});
