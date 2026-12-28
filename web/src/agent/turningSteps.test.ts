import { describe, expect, it } from "vitest";
import type { Built, Project, Step } from "../core/types";
import { defaultInlay, STEP_LABELS, stepToolIds } from "../state/model";
import { STEP_TYPES, turningBuiltSaid, turningChecked } from "./turningSteps";

describe("the steps that turn the bar as they cut", () => {
  it("have a name and are among the types an agent adds", () => {
    expect([STEP_LABELS.lathe, STEP_LABELS.part_off]).toEqual(["Lathe profile", "Part off"]);
    expect(STEP_TYPES).toEqual(["vcarve", "flat", "pocket", "facing", "contour", "chamfer", "drill", "thread", "finish", "glue", "saw", "turn", "lathe", "grooves", "part_off"]);
  });

  it("name their mills", () => {
    const step = (task: object) => ({ id: "s", name: "s", material: "hardwood", regionIds: [], task }) as unknown as Step;
    expect(stepToolIds(step({ ...defaultInlay("lathe"), clearingToolIds: ["a", "b"] }))).toEqual(["a", "b"]);
    expect(stepToolIds(step({ ...defaultInlay("part_off"), toolId: "c" }))).toEqual(["c"]);
    expect(stepToolIds(step(defaultInlay("part_off")))).toEqual([]);
  });

  it("say where material is left, how the part hangs and how slow the file goes, and nothing of any other file", () => {
    const made = { slowest: 0.0951, parted: [{ model: 1, neck: 2, at: 12.00004 }], leftStanding: [{ from: 1, to: 2, deep: 0.5, groove: true }] } as unknown as Built;
    expect(turningBuiltSaid(made)).toEqual({ slowest: 0.095, parted: [{ model: 1, neck: 2, at: 12 }], leftStanding: [{ from: 1, to: 2, deep: 0.5, groove: true }] });
    expect(turningBuiltSaid({ slowest: null } as unknown as Built)).toEqual({});
  });

  it("hold no shapes and name a part of the drawing", () => {
    const project = { design: { models: [{ id: 1, name: "peg", at: [0, 0] }] } } as unknown as Project;
    const step = (model: number, regionIds: number[] = []) => ({ regionIds, task: { ...defaultInlay("lathe"), model } }) as unknown as Step;
    const refused = (why: string) => new Error(why);
    expect(() => turningChecked(step(1, [0]), project, refused)).toThrow("holds no shapes");
    expect(() => turningChecked(step(2), project, refused)).toThrow("2 is none");
    expect(turningChecked(step(1), project, refused).regionIds).toEqual([]);
  });
});
