import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { newProject, newStep } from "../state/model";
import { shownFromList } from "./listShown";

const blank = newProject("Knob");
const pocket = { ...newStep("pocket", [1], [], blank.setup), id: "flat" };
const lathe = { ...pocket, id: "lathe", task: { type: "lathe", model: 1 } as unknown as typeof pocket.task };
const bar = (steps: Project["steps"], held: "axis" | "bed" = "axis"): Pick<Project, "base" | "steps"> => ({ base: { ...blank.base, held }, steps });

describe("a step's preview out of the list", () => {
  it("is of every step of a bar's list that turns it in a cut, a flat above the turning too", () => {
    const p = bar([pocket, lathe]);
    expect(shownFromList(p, "flat")).toBe(true);
    expect(shownFromList(p, "lathe")).toBe(true);
  });

  it("is not of a list that does not turn the bar in a cut, nor of the bed", () => {
    expect(shownFromList(bar([pocket]), "flat")).toBe(false);
    expect(shownFromList(bar([pocket, lathe], "bed"), "flat")).toBe(false);
  });

  it("counts a suppressed turning step for its own preview alone", () => {
    const p = bar([pocket, { ...lathe, suppressed: true }]);
    expect(shownFromList(p, "flat")).toBe(false);
    expect(shownFromList(p, "lathe")).toBe(true);
  });
});
