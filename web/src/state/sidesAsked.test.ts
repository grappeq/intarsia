import { describe, expect, it } from "vitest";
import { project, turn } from "../model/testParts";
import { sidesAskedKey, sidesQuestion } from "./sidesAsked";
import { sidesKey } from "./turn";

describe("what the core is asked for the sides", () => {
  it("is as ever for a list with no slant: no drawing, and the key of the steps", () => {
    for (const steps of [[], [turn()], [turn("t", { task: { type: "turn", to: 90 } })]]) {
      const p = project(steps);
      expect(sidesAskedKey(p)).toBe(sidesKey(p.steps));
      expect(sidesQuestion(p).design).toBeNull();
    }
  });

  it("has the drawing at a slant, for the size", () => {
    const p = project([turn("t", { task: { type: "turn", to: 30 } })]);
    expect(sidesQuestion(p)).toBe(p);
    expect(sidesAskedKey(p)).toBe(`${sidesKey(p.steps)}#70,50,12,rectangular`);
  });
});
