// Why a tick the bar holds does not count, told apart as the core's step line tells it. Made-up jaw.
import { describe, expect, it } from "vitest";
import type { JawsOnBar, JawsTicked, JawsTickedFor } from "../core/types";
import { tickLine } from "./barBetween";

const jaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }, { wide: 9, out: 5 }], thick: 10 };
const of: JawsTickedFor = { jaws, heldOn: "tip", bar: { sides: [20, 30] }, at: 10 };
const said = { readings: [32, 46, 64], tickedFor: of } as JawsOnBar;
const line = (ticked: Partial<JawsTicked>) => tickLine({ readings: [32, 46, 64], of, ...ticked }, said);

describe("the line of a tick that does not count", () => {
  it("says there is none", () => expect(tickLine(undefined, said)).toBe("Not ticked: no file for this bar."));

  it("says readings of this very jaw, face and bar are too small or too large", () => {
    expect(line({ readings: [32, 41.9, 64] })).toBe("The ticked readings are too small for this face: no file until it is measured again.");
    expect(line({ readings: [32, 46.06, 64] })).toBe("The ticked readings are too large for this face: no file until it is measured again.");
    // As many as the steps, or none of them is of one.
    expect(line({ readings: [32] })).toContain("not one for each step");
    // Sides the other way up are the same bar.
    expect(line({ readings: [20, 46, 64], of: { ...of, bar: { sides: [30, 20] } } })).toContain("too small");
  });

  it("says another jaw, face or bar where it is one", () => {
    const others: Partial<JawsTickedFor>[] = [{ heldOn: "inner" }, { at: 11 }, { bar: { diameter: 20 } }, { bar: { sides: [20, 31] } }, { jaws: { ...jaws, thick: 11 } }, { jaws: { ...jaws, steps: jaws.steps.slice(1) } }];
    for (const other of others) expect(line({ readings: [20], of: { ...of, ...other } }), JSON.stringify(other)).toContain("another jaw, face or bar");
  });
});
