import { describe, expect, it } from "vitest";
import type { Project, Step } from "../core/types";
import { hasRapid, lowPart, lowPartAdvice, lowPartSentence, rapidOf } from "./rapid";

const RAPID = { line: 12, message: "A rapid move goes through the stock.", kind: "rapid" as const };
const OTHER = { line: 13, message: "The tool breaks.", kind: "bottom" as const };
const step = (id: string, type: string, tied = true, suppressed = false, depth?: number): Step =>
  ({ id, name: id, regionIds: tied ? [11] : [0], suppressed, task: { type, ...(depth !== undefined ? { depth } : {}), ...(tied ? { fromModel: {} } : {}) } }) as unknown as Step;

/** A stock of 18 mm with a part of 12 mm, lifted as given, and the steps before it. */
function project(steps: Step[], part: { lift?: number; height?: number; other?: number } = {}, thickness = 18): Pick<Project, "steps" | "design" | "base"> {
  return {
    steps,
    base: { thickness } as Project["base"],
    design: { regions: [{ id: 0, outer: [], holes: [] }, { id: 11, outer: [], holes: [], feature: { model: 1, key: "k", kind: "area", floor: 1 } }], models: [{ id: 1, size: [10, 10, part.height ?? 12], lift: part.lift }, ...(part.other !== undefined ? [{ id: 2, size: [10, 10, part.other] }] : [])] },
  } as unknown as Pick<Project, "steps" | "design" | "base">;
}

describe("a rapid move through material", () => {
  it("is found among the problems by its kind, not by its words", () => {
    expect(hasRapid([RAPID])).toBe(true);
    expect(hasRapid([OTHER])).toBe(false);
    expect(hasRapid([{ ...OTHER, message: RAPID.message } as typeof OTHER])).toBe(false);
    expect(hasRapid([])).toBe(false);
  });

  it("lists the rapid ones in the file's order", () => {
    expect(rapidOf([OTHER, RAPID, { ...RAPID, line: 20 }])).toEqual([RAPID, { ...RAPID, line: 20 }]);
    expect(rapidOf([OTHER])).toEqual([]);
  });
});

/** The cause and its advice as the page says them, or null. */
const hint = (p: Pick<Project, "steps" | "design" | "base">, id: string): string | null => {
  const low = lowPart(p, id);
  return low ? `${lowPartSentence(low)} ${lowPartAdvice(low)}` : null;
};

describe("a part lower than the stock", () => {
  it("says how far below, and what to do, where the step has depths from the part and no facing comes before it", () => {
    const p = project([step("a", "pocket")]);
    expect(hint(p, "a")).toBe("The part's top is 6 mm below the stock's top and nothing cuts that material first. Add a Facing before this operation, or make the stock 12 mm thick.");
  });

  it("has a lift count: the part's top is its height and its lift", () => {
    expect(hint(project([step("a", "pocket")], { lift: 2 }), "a")).toContain("is 4 mm below");
    expect(hint(project([step("a", "pocket")], { lift: 2 }), "a")).toContain("make the stock 14 mm thick");
  });

  it("says nothing where the part is level with the stock, or higher", () => {
    expect(hint(project([step("a", "pocket")], { height: 18 }), "a")).toBeNull();
    expect(hint(project([step("a", "pocket")], { height: 12, lift: 6 }), "a")).toBeNull();
    expect(hint(project([step("a", "pocket")], { height: 20 }), "a")).toBeNull();
  });

  it("says nothing where a facing that reaches the part's top comes before the step, unless it is suppressed or comes after", () => {
    // The part's top is 6 mm below the stock's: a facing has to go down 6 mm.
    expect(hint(project([step("f", "facing", false, false, 6), step("a", "pocket")]), "a")).toBeNull();
    expect(hint(project([step("f", "facing", false, false, 8), step("a", "pocket")]), "a")).toBeNull();
    expect(hint(project([step("f", "facing", false, true, 6), step("a", "pocket")]), "a")).not.toBeNull();
    expect(hint(project([step("a", "pocket"), step("f", "facing", false, false, 6)]), "a")).not.toBeNull();
  });

  it("is not silenced by a facing too shallow to reach the part's top", () => {
    expect(hint(project([step("f", "facing", false, false, 5.9), step("a", "pocket")]), "a")).not.toBeNull();
    expect(hint(project([step("f", "facing", false, false, 0), step("a", "pocket")]), "a")).not.toBeNull();
    expect(hint(project([step("f", "facing", false), step("a", "pocket")]), "a")).not.toBeNull();
  });

  it("says a thinner stock only where no part of the project would then stand higher than it", () => {
    // Stock 20: part A's top 6, part B's 12, a step on A: only the facing is advised.
    const p = project([step("a", "pocket")], { height: 6, other: 12 }, 20);
    expect(hint(p, "a")).toBe("The part's top is 14 mm below the stock's top and nothing cuts that material first. Add a Facing before this operation.");
    // With the other part no taller, both are advised.
    expect(hint(project([step("a", "pocket")], { height: 12, other: 6 }, 20), "a")).toContain("or make the stock 12 mm thick.");
  });

  it("says the cause as a fact, with no \"if\": the moves show that nothing cuts the material first", () => {
    expect(hint(project([step("a", "pocket")]), "a")).not.toContain(" if ");
  });

  it("says no thinner stock for a round bar on the 4th axis, which has no thickness to set", () => {
    const flat = project([step("a", "pocket")]);
    const round = { ...flat, base: { ...flat.base, held: "axis", bar: "round" } as Project["base"] };
    expect(hint(round, "a")).toMatch(/Add a Facing before this operation\.$/);
    const square = { ...flat, base: { ...flat.base, held: "axis" } as Project["base"] };
    expect(hint(square, "a")).toMatch(/or make the stock 12 mm thick\.$/);
  });

  it("says nothing of a step on drawn shapes, or one that is not there", () => {
    expect(hint(project([step("a", "pocket", false)]), "a")).toBeNull();
    expect(hint(project([step("a", "pocket")]), "gone")).toBeNull();
    expect(hint({ ...project([step("a", "pocket")]), design: null } as never, "a")).toBeNull();
  });
});
