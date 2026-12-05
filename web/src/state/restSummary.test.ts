import { describe, expect, it } from "vitest";
import { stepSummary } from "./model";
import type { Step } from "../core/types";

const pocket = (task: object): Step => ({ id: "p", name: "P", regionIds: ["a", "b"], task: { type: "pocket", depth: 2, startDepth: 0, ...task } }) as unknown as Step;

describe("the line of a pocket that clears only what is left", () => {
  it("ends with it, and only then", () => {
    expect(stepSummary(pocket({}))).toBe("Pocket 2 mm deep, 2 shapes");
    expect(stepSummary(pocket({ rest: true }))).toBe("Pocket 2 mm deep, 2 shapes · only what is left");
    expect(stepSummary(pocket({ rest: undefined }))).toBe("Pocket 2 mm deep, 2 shapes");
  });
});
