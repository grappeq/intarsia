// What an agent is told of a Facing that cuts into a part: a FAULT, in words of its own, for the part and for each side.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));

import type { Project, StockTimeline } from "../core/types";
import { pocket, project as projectOf } from "../model/testParts";
import type { Timeline } from "../state/store";
import { againstLegend, describeAgainst, describeHeldAt, describeLastCheck, describeLastStep } from "./check";

const NOTHING = { left: null, leftSloped: null, cutInto: null };
const FACED = { most: 1, at: [3, 4], area: 6, stepId: "f" };
const DRAWN = { most: 0.5, at: [5, 6], area: 2, stepId: "d" };
const facing = { ...pocket("f", []), name: "Level", task: { type: "facing" } } as unknown as Project["steps"][number];
const project: Project = projectOf([facing, pocket("d", [])]);

/** A list of one step, the Facing, and a part with `part` besides. */
function listOf(part: Record<string, unknown>, cutInto: unknown = FACED): StockTimeline {
  return {
    steps: [{ stepId: "f", tied: false, warnings: [], against: [{ model: 1, held: NOTHING, cutInto }] }],
    models: [{ model: 1, name: "Block", unchecked: null, cells: 10, end: NOTHING, tied: null, drawn: null, ...part }],
    smallest: 0.05,
  } as unknown as StockTimeline;
}
const answer = (part: Record<string, unknown>) => describeAgainst(listOf(part), project) as any;
const of = (part: Record<string, unknown>) => answer(part).againstModels[0];

describe("a Facing that cuts into a part", () => {
  it("is a FAULT of the part, under a name of its own", () => {
    const part = of({ faced: FACED });
    expect(part.says).toBe("FAULT: a Facing took up to 1 mm out of the part (Level)");
    expect(part.tookOutByFacing).toMatchObject({ most: 1, at: [3, 4], stepId: "f", step: "Level" });
    expect(part).toMatchObject({ tookOutByDrawnStep: null, tookOutByStepTiedToTheModel: null });
    expect(answer({ faced: FACED }).againstMeaning).toContain("(tookOutByFacing) made a FAULT");
    const lines = describeLastCheck({ result: listOf({ faced: FACED }), project, errors: [] } as unknown as Timeline, project).lastCheck!;
    expect(lines.get(1)).toContain("FAULT: a Facing took up to 1 mm");
  });

  it("stands beside a drawn step's cut, which is no fault", () => {
    const part = of({ faced: FACED, drawn: DRAWN });
    expect(part.says).toBe("FAULT: a Facing took up to 1 mm out of the part (Level); a drawn step took up to 0.5 mm out of the part, as drawn (d)");
    expect(of({ drawn: DRAWN }).says).toBe("a drawn step took up to 0.5 mm out of the part, as drawn (d)");
  });

  it("is what accounts for the cut that stands at the end, unless that is deeper", () => {
    const end = (most: number) => ({ ...NOTHING, cutInto: { most, at: [3, 4], area: 6 } });
    const named = of({ faced: FACED, end: end(1) });
    expect(named.cutIntoWithNoStepKnown).toBeNull();
    expect(named.says).not.toContain("deeper than any step named");
    expect(of({ faced: FACED, end: end(2) }).cutIntoWithNoStepKnown).toMatchObject({ most: 2 });
  });

  it("is a FAULT of its side, at a quarter angle and at a slant", () => {
    const sides = [
      { side: 1, face: "top", tied: null, faced: FACED, drawn: null, end: NOTHING },
      { side: 2, face: null, angle: 30, tied: null, faced: FACED, drawn: DRAWN },
      { side: 3, face: "bottom", tied: null, drawn: DRAWN, end: NOTHING },
    ];
    const [quarter, slant, other] = of({ faced: FACED, sides }).sides;
    expect(quarter.says).toBe("FAULT: a Facing of this side took up to 1 mm out of the part");
    expect(quarter.tookOutByFacing).toMatchObject({ most: 1, stepId: "f", step: "Level" });
    expect(slant.says).toBe("FAULT: a Facing of this side took up to 1 mm out of the part; a drawn step of this side took up to 0.5 mm out of the part, as drawn");
    expect(slant.tookOutByFacing.atIsOn).toContain("30");
    expect(other.says).not.toContain("FAULT");
    expect(other.tookOutByFacing).toBeNull();
  });

  it("is a FAULT after its own step", () => {
    const [held] = describeHeldAt(listOf({ faced: FACED }), project, 1).heldAtThisPoint!;
    expect(held.says).toBe("FAULT: this Facing took up to 1 mm out of the part");
    const [last] = describeLastStep(listOf({ faced: FACED }), project, 1).lastStepTook! as any[];
    expect(last).toMatchObject({ says: "FAULT: this Facing took up to 1 mm out of the part", tookOutOfThePart: { most: 1 } });
  });

  it("is not said where nothing is found of one", () => {
    const part = of({});
    expect(part.says).toBe("the stock is as the part has it");
    expect(part.tookOutByFacing).toBeNull();
    const [last] = describeLastStep(listOf({}, null), project, 1).lastStepTook! as any[];
    expect(last.says).toBeUndefined();
  });

  it("is red in the picture's legend, as a fault", () => {
    const means = againstLegend(0.05, "#c8a97e").colours.map((c) => c.means);
    expect(means).toContain("a cut into a part by a step tied to the model, by a Facing, or by none known: a FAULT");
    expect(means).toContain("a cut into a part by any other drawn step: what the user drew, no fault");
  });
});
