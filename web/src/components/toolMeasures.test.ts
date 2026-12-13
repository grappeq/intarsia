import { describe, expect, it } from "vitest";
import type { Tool } from "../core/types";
import { secondHeading, secondMeasure } from "./toolMeasures";

const tool = (kind: Tool["kind"], rest: Partial<Tool> = {}) => ({ id: "t", name: "T", kind, diameter: 3, ...rest }) as Tool;

describe("the second measure of a tool in a picker", () => {
  it("is a ball's radius where only balls are listed, and its flute length beside other kinds", () => {
    expect(secondMeasure(tool("ball_end", { fluteLength: 12 }), ["ball_end"])).toBe("R1.5");
    expect(secondMeasure(tool("ball_end", { fluteLength: 12 }), ["flat_end", "v_bit", "ball_end"])).toBe("12");
    expect(secondMeasure(tool("ball_end"), ["flat_end", "ball_end"])).toBe("–");
    expect(secondHeading(["ball_end"])).toEqual({ text: "Radius", title: "Radius of the ball, mm" });
    expect(secondHeading(["flat_end", "v_bit", "ball_end"]).text).toBe("Flute");
  });

  it("is what it was for the other kinds", () => {
    expect(secondMeasure(tool("v_bit", { tipAngle: 60 }), ["v_bit"])).toBe("60°");
    expect(secondMeasure(tool("corner_round", { cornerRadius: 2 }), ["corner_round"])).toBe("R2");
    expect(secondMeasure(tool("flat_end", { fluteLength: 10 }), ["flat_end"])).toBe("10");
    expect(secondHeading(["v_bit"]).text).toBe("Angle");
    expect(secondHeading(["corner_round"]).text).toBe("Radius");
    expect(secondHeading(["v_bit", "corner_round"]).text).toBe("Angle / R");
  });
});
