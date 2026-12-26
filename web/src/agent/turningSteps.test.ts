import { describe, expect, it } from "vitest";
import type { Step } from "../core/types";
import { defaultInlay, STEP_LABELS, stepToolIds } from "../state/model";
import { STEP_TYPES } from "./turningSteps";

describe("the steps that turn the bar as they cut", () => {
  it("have a name and are not among the types an agent adds", () => {
    expect([STEP_LABELS.lathe, STEP_LABELS.part_off]).toEqual(["Lathe profile", "Part off"]);
    expect(STEP_TYPES).toEqual(["vcarve", "flat", "pocket", "facing", "contour", "chamfer", "drill", "thread", "glue", "saw", "turn"]);
  });

  it("name their mills", () => {
    const step = (task: object) => ({ id: "s", name: "s", material: "hardwood", regionIds: [], task }) as unknown as Step;
    expect(stepToolIds(step({ ...defaultInlay("lathe"), clearingToolIds: ["a", "b"] }))).toEqual(["a", "b"]);
    expect(stepToolIds(step({ ...defaultInlay("part_off"), toolId: "c" }))).toEqual(["c"]);
    expect(stepToolIds(step(defaultInlay("part_off")))).toEqual([]);
  });
});
