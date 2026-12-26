// What to do before a file is run, by kind: no window is needed to sort it.

import { describe, expect, it } from "vitest";
import { KINDS, OTHER } from "./BeforeCut";
import { byKind } from "./noteKinds";

// The stylesheet as a file: the tests run without a browser, where a stylesheet imported is empty.
const fs: { readFileSync(path: URL, encoding: "utf8"): string } = await import("node:" + "fs");
const css = fs.readFileSync(new URL("../app.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

describe("a row of marks", () => {
  it.each([".before-marks", ".check-marks", ".note-marks"])("%s goes on to a next line where the card is too narrow for it", (selector) => {
    const bodies = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter(([, selectors]) => selectors.split(",").some((s) => s.trim() === selector));
    expect(bodies.map(([, , body]) => body).join("\n")).toMatch(/flex-wrap:\s*wrap/);
  });
});

describe("the marks of what to do before cutting", () => {
  it("give a chamfer's edge its own mark, after a joined file's step name too", () => {
    const said = "Run this after the edge has been cut. The V-bit's tip runs 1 mm outside the outline, where it expects the material to be gone already; in uncut material it leaves a V-groove instead.";
    const groups = byKind([said, `Step 1: Bevel: ${said}`], KINDS, OTHER, false, ["Step 1: Bevel"]);
    expect(groups.map((g) => g.title)).toEqual(["Edge first"]);
    expect(groups[0].sentences).toEqual([said]);
  });

  it("give how far a bit must stick out its own mark", () => {
    const said = "\"Ø1 end mill\" must stick out 14 to 46 mm.";
    const groups = byKind([said, `Step 2: Pocket: ${said}`], KINDS, OTHER, false, ["Step 2: Pocket"]);
    expect(groups.map((g) => g.title)).toEqual(["Stick-out"]);
  });

  it("give a bit's stick-out its mark whatever its name holds, a double quote too", () => {
    const said = "\"1/8\" end mill\" must stick out at least 14 mm.";
    expect(byKind([said], KINDS, OTHER).map((g) => g.title)).toEqual(["Stick-out"]);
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
  it("say what has to be cut first: the material above its shapes, or the edges a chamfer follows", () => {
    const groups = byKind(
      [
        "Run this after the material above 6 mm is gone: its shapes start at the part's top.",
        "Run this after the material above its shapes is gone: 6 mm over shape 12, 11 mm over shape 13.",
        "Run this after the material above 11 mm is gone over shape 13, where it starts.",
        "Run this after the part's outline has been cut. The V-bit's tip runs 1 mm outside the outline, where it expects the material to be gone already; in uncut material it leaves a V-groove instead.",
        "Run this after the part's outline and shape 11 have been cut. The V-bit's tip runs 1 mm outside the outline, where it expects the material to be gone already; in uncut material it leaves a V-groove instead.",
        "Put a spoilboard under the stock: the pocket goes 0.2 mm past its bottom.",
      ],
      KINDS,
      OTHER,
    );
    expect(groups.map((g) => [g.title, g.sentences.length])).toEqual([
      ["Material above first", 3],
      ["Edge first", 2],
      ["Spoilboard", 1],
    ]);
  });

  it("give the file that counts on material being gone its own mark, after a joined file's step name too", () => {
    const said = 'Run this after "outer" is done: it takes away material this file counts on being gone.';
    const groups = byKind([said, `Step 2: Inner: ${said}`], KINDS, OTHER, false, ["Step 2: Inner"]);
    expect(groups.map((g) => g.title)).toEqual(["Material taken away first"]);
    expect(groups[0].sentences).toEqual([said]);
  });

  it("give the same mark where several steps take the material away", () => {
    const said = 'Run this after "more" and "round" are done: they take away material this file counts on being gone.';
    const groups = byKind([said], KINDS, OTHER, false);
    expect(groups.map((g) => g.title)).toEqual(["Material taken away first"]);
  });

  it("leave what drawn steps say of the material above their start where it was", () => {
    const groups = byKind(
      [
        'Make sure the material above the start is gone at least 3.175 mm wide over each hole: the shank of "Ø3", that wide, comes 7.07 mm below the surface.',
        'Make sure the material above the start is gone at least 3.57 mm wide along the line: "60° V-groove Ø12 S6" is that wide at the surface.',
      ],
      KINDS,
      OTHER,
    );
    expect(groups.map((g) => [g.title, g.sentences.length])).toEqual([["Before cutting", 2]]);
  });
});

// A file cut in the stock says "stock", a plug's or insert's file says "board": the marks know both.
describe("the marks, for the stock and for a plug's board", () => {
  it("know the work origin's checks in either", () => {
    const groups = byKind(
      [
        "Check that the board is 4 mm thick, as Z0 is on the bed under it and every depth counts on that thickness.",
        "Check that the stock is 18 mm thick, as Z0 is on the bed under it and every depth counts on that thickness.",
        "Cut the board to exactly 40 × 30 mm, as the work origin is its top right corner.",
        "Cut the stock to exactly 200 × 150 mm, as the work origin is its top right corner.",
      ],
      KINDS,
      OTHER,
    );
    expect(groups.map((g) => [g.title, g.sentences.length])).toEqual([["Work origin", 4]]);
  });
});

describe("the mark of a cut right through a bar on the 4th axis", () => {
  it("is its own, after a joined file's step name too", () => {
    const said = "This cut comes out into air under the bar: what it frees is loose once it is through.";
    const groups = byKind([said, `Step 1: Slot: ${said}`], KINDS, OTHER, false, ["Step 1: Slot"]);
    expect(groups.map((g) => g.title)).toEqual(["Loose once through"]);
    expect(groups[0].sentences).toEqual([said]);
  });
});
