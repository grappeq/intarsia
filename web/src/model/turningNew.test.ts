import { describe, expect, it } from "vitest";
import type { PlacedModel, Project, Step } from "../core/types";
import { DEFAULT_SETUP, missingFor, newProject } from "../state/model";
import { NEEDS_THE_AXIS, newTurningStep, partEndChange, turningPart } from "./turningNew";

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
      ["lathe", { type: "lathe", model: 3, clearingToolIds: [], allowance: 0.2, ridge: 0.02 }],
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

describe("the end of a new parting off", () => {
  const off = (model: number, end?: "far", suppressed = false) => ({ id: `o${model}${end ?? ""}`, name: "Part off", regionIds: [], suppressed, task: { type: "part_off", model, toolId: null, neck: 2, ...(end ? { end } : {}) } }) as unknown as Step;
  const made = (steps: Step[], held = true, named?: unknown) => {
    const bar = project([part(3), part(4)]);
    const step = newTurningStep("part_off", { ...bar, steps, base: { ...bar.base, ...(held ? { farEnd: "tailstock" as const } : {}) } }, DEFAULT_SETUP, 3, named);
    if (!("step" in step)) throw new Error(step.refused);
    return step.step.task.type === "part_off" ? (step.step.task.end ?? "chuck") : "";
  };

  it("is the one by the chuck first, then the far one where that end is held", () => {
    expect(made([])).toBe("chuck");
    expect(made([off(3)])).toBe("far");
    expect(made([off(3)], false)).toBe("chuck");
    expect(made([off(3, "far")])).toBe("chuck");
    expect(made([off(3), off(3, "far")])).toBe("chuck");
    // Another part's ends and a step switched off take none.
    expect(made([off(4)])).toBe("chuck");
    expect(made([off(3, undefined, true)])).toBe("chuck");
  });

  it("is the one named", () => {
    expect(made([], true, "far")).toBe("far");
    expect(made([off(3)], true, "chuck")).toBe("chuck");
  });

  it("changed to the chuck's, takes no neck below 0 with it", () => {
    expect(partEndChange({ neck: -0.2 }, "chuck", true)).toEqual({ end: undefined, neck: 0 });
    expect(partEndChange({ neck: -0.2 }, "chuck", false)).toEqual({ end: undefined, neck: 2 });
    expect(partEndChange({ neck: 0 }, "chuck", false)).toEqual({ end: undefined, neck: 2 });
    expect(partEndChange({ neck: 0 }, "chuck", true)).toEqual({ end: undefined, neck: 0 });
    expect(partEndChange({ neck: 3 }, "far", true)).toEqual({ end: "far", neck: 3 });
  });
});
