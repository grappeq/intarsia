// What to do before a file is run, by kind: no window is needed to sort it.

import { describe, expect, it } from "vitest";
import { KINDS, OTHER } from "./BeforeCut";
import { byKind } from "./noteKinds";

describe("the marks of what to do before cutting", () => {
  it("give a chamfer's edge its own mark, after a joined file's step name too", () => {
    const said = "Run this after the edge has been cut. The V-bit's tip runs 1 mm outside the outline, where it expects the wood to be gone already; in uncut wood it leaves a V-groove instead.";
    const groups = byKind([said, `Step 1: Bevel: ${said}`], KINDS, OTHER, false, ["Step 1: Bevel"]);
    expect(groups.map((g) => g.title)).toEqual(["Edge first"]);
    expect(groups[0].sentences).toEqual([said]);
  });

  it("know the spoilboard and the tape, and gather the rest under one mark", () => {
    const groups = byKind(
      [
        "Put a spoilboard under the stock: the cut goes 0.2 mm past its bottom.",
        "Hold the inserts down with tape: without tabs they come loose on the last pass and can be thrown by the tool.",
        "Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass.",
        "Make sure nothing stands in the way of the step before \"Pocket\", or put the facing first.",
      ],
      KINDS,
      OTHER,
    );
    expect(groups.map((g) => g.title)).toEqual(["Spoilboard", "Tape", "Before cutting"]);
  });
});
