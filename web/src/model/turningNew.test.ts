import { describe, expect, it } from "vitest";
import type { PlacedModel, Project } from "../core/types";
import { DEFAULT_SETUP, missingFor, newProject } from "../state/model";
import { NEEDS_THE_AXIS, newTurningStep, turningPart } from "./turningNew";

const part = (id: number, name = `part ${id}`) => ({ id, name, fingerprint: "f", up: "+z", at: [id * 10, 5], size: [20, 10, 10] }) as unknown as PlacedModel;
const project = (models: PlacedModel[], held: "axis" | "bed" = "axis"): Project => ({
  ...newProject("Bar"),
  design: { sourceName: "", width: 100, height: 30, scale: 1, mirror: false, regions: [], models },
  base: { thickness: 30, material: "hardwood", ...(held === "axis" ? { held } : {}) },
});

describe("a new step that turns the bar", () => {
  it("is of the only part, or of the one named", () => {
    expect(turningPart(project([part(3)]))).toEqual({ model: 3 });
    expect(turningPart(project([part(1), part(2)]), 2)).toEqual({ model: 2 });
    expect(turningPart(project([part(1), part(2)]))).toEqual({ refused: expect.stringContaining('1 ("part 1"), 2 ("part 2")') });
    expect(turningPart(project([part(1)]), 5)).toEqual({ refused: expect.stringContaining("5 is none") });
    expect(turningPart(project([]))).toEqual({ refused: expect.stringContaining("has none") });
  });

  it("starts with the core's defaults, and waits only for its mill", () => {
    for (const [type, task] of [
      ["lathe", { type: "lathe", model: 3, clearingToolIds: [], allowance: 0.2, ridge: 0.02, neck: 2 }],
      ["part_off", { type: "part_off", model: 3, toolId: null, neck: 2 }],
    ] as const) {
      const made = newTurningStep(type, project([part(3)]), DEFAULT_SETUP);
      if (!("step" in made)) throw new Error(made.refused);
      expect(made.step.task).toEqual(task);
      expect(made.step.regionIds).toEqual([]);
      expect(missingFor(made.step)).toBe("Choose a flat end mill first.");
    }
  });

  it("is refused with the stock on the bed", () => {
    expect(newTurningStep("lathe", project([part(3)], "bed"), DEFAULT_SETUP)).toEqual({ refused: NEEDS_THE_AXIS });
  });
});
