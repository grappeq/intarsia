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

describe("the marks of what to do before a step tied to the model", () => {
  it("say what has to be cut first: the wood above its shapes, or the edges a chamfer follows", () => {
    const groups = byKind(
      [
        "Run this after the wood above 6 mm is gone: its shapes start at the part's top.",
        "Run this after the wood above its shapes is gone: 6 mm over shape 12, 11 mm over shape 13.",
        "Run this after the wood above 11 mm is gone over shape 13, where it starts.",
        "Run this after the part's outline has been cut. The V-bit's tip runs 1 mm outside the outline, where it expects the wood to be gone already; in uncut wood it leaves a V-groove instead.",
        "Run this after the part's outline and shape 11 have been cut. The V-bit's tip runs 1 mm outside the outline, where it expects the wood to be gone already; in uncut wood it leaves a V-groove instead.",
        "Put a spoilboard under the stock: the pocket goes 0.2 mm past its bottom.",
      ],
      KINDS,
      OTHER,
    );
    expect(groups.map((g) => [g.title, g.sentences.length])).toEqual([
      ["Wood above first", 3],
      ["Edge first", 2],
      ["Spoilboard", 1],
    ]);
  });

  it("leave what drawn steps say of the wood above their start where it was", () => {
    const groups = byKind(
      [
        'Make sure the wood above the start is gone at least 3.175 mm wide over each hole: the shank of "Ø3", that wide, comes 7.07 mm below the surface.',
        'Make sure the wood above the start is gone at least 3.57 mm wide along the line: "60° V-groove Ø12 S6" is that wide at the surface.',
      ],
      KINDS,
      OTHER,
    );
    expect(groups.map((g) => [g.title, g.sentences.length])).toEqual([["Before cutting", 2]]);
  });
});
