import { describe, expect, it } from "vitest";
import { CHECKS, NOTES, OTHER_CHECK, OTHER_NOTE, bare, byKind, checkCount, kindOf } from "./noteKinds";

// Sentences as the core writes them (crates/inlay-core/src/build.rs and timeline.rs).
const SAID_CHECKS: [string, string][] = [
  ["An open line is left out: only a contour can run along it.", "Open lines left out"],
  ["3 open lines are left out: only a contour can run along them.", "Open lines left out"],
  ["About 12 mm of the design is too narrow for the plug to seat to its 2 mm engagement. These parts are marked on the drawing.", "Too narrow for the plug"],
  ["Some of the shapes lie outside the stock, and the tool cuts there too. Keep clamps, stops and pins out of its way.", "Shapes outside the stock"],
  ['The flute length of "V-bit" is unknown, so the depth could not be checked against it.', "Flute length unknown"],
  ['"Ø6" (6 mm) is too wide to fit anywhere in the pocket, so it is not used.', "A tool is not used"],
  ['"Ø3" finds nothing left to cut in the pocket after the tools before it, so it is not used. Put larger tools first.', "A tool is not used"],
  ['The parts cannot follow the drawing exactly: "Ø3" rounds every corner to its 1.5 mm radius and cannot enter anything narrower than 3 mm, which leaves out 2 mm² and adds 1 mm². What is cut is dashed on the drawing.', "Not cut as drawn"],
  ['14 mm² of the shapes is not cut: "Ø6" rounds inside corners to its 3 mm radius and cannot enter anything narrower than 6 mm. What is cut is dashed on the drawing.', "Not cut as drawn"],
  ["The insert overlaps the base board by 8 mm²: it will not go in without trimming.", "The insert does not fit"],
  ["The shapes are cut on their outlines, not outside them: an open line is among them, and one contour cuts one way. Put them in a contour of their own to cut outside them.", "Cut on the outlines"],
  ["The shape is not a circle: it is drilled at its centre of area, 3 mm wide.", "Not a circle"],
  ["2 of the shapes are not circles: each is drilled at its centre of area, 3 mm wide.", "Not a circle"],
  ["One of the shapes is bent round its centre of area, so its hole lands outside it. Draw a circle where the hole is to be.", "A hole lands outside its shape"],
  ["The shape is hollow at its centre of area, so its hole lands in the hollow, outside it. Draw a circle where the hole is to be.", "A hole lands outside its shape"],
  ["2 of the shapes are hollow at their centre of area, so their holes land in the hollow, outside them. Draw a circle where the hole is to be.", "A hole lands outside its shape"],
  ['12 mm² is left on the shapes: "Ø6" rounds their inside corners to a 3 mm radius and cannot enter a hole or a gap narrower than 6 mm. What is cut is dashed on the drawing.', "Not cut as drawn"],
  ['One of the holes is drawn 5.3 mm wide, but "Ø3×12 Drill S3.175" is 3 mm: it comes out as wide as the drill.', "Not drilled as wide as drawn"],
  ['The holes are drawn 4 to 5 mm wide, but "Ø3" is 3 mm: they come out as wide as the end mill.', "Not drilled as wide as drawn"],
  ["The outlines are too short for tabs, so none are left.", "No tabs"],
  ['The pocket of "Star" is cut later in the list, so there is nothing to glue into yet. Move this step below it.', "Glued in before its pocket"],
  ["It rests 0.4 mm higher than designed: something on the stock holds it up.", "Sits higher than designed"],
  ['Nothing of "Star" stands more than 0.5 mm above the surface any more: there is nothing to saw off.', "Nothing to saw off"],
  ['"Ø3" is plunged straight down, which only an end mill that cuts at its centre can do. The holes have a flat floor.', "Needs an end mill that cuts at its centre"],
  ["The drill's point is 0.9 mm long, so a hole this shallow never gets as wide as the drill.", "Not drilled to full width"],
  ["The wood stands 1 mm above the surface where this facing cuts, but its first pass starts 1 mm below it: the tool would go 2 mm into the wood at once.", "The facing starts in the wood"],
];

const SAID_NOTES: [string, string][] = [
  ['"Ø3" runs its Face finish row: 18000 rpm, feed 250 mm/min, 1 mm per pass.', "Cutting settings"],
  ['"Ø3" removes only 0.4 mm² of the pocket. The V-bit could do that without the extra tool change.', "Tool barely used"],
  ["The inserts are mirrored: glue them in face down.", "Mirrored"],
  ["The plug is mirrored: glue it in face down, then saw or plane off the backer, 1.5 mm above the surface.", "Mirrored"],
  ['"Big 6 mm" cuts the inserts out. Below the first 2.5 mm it leaves inward corners rounded to 2.25 mm.', "Inserts cut out"],
  ["4 tabs 4 mm wide and 1 mm thick hold the inserts to their board. Cut them and sand the edge flush before fitting.", "Tabs"],
  ["4 tabs 4 mm wide and 1 mm thick are left across the cut. Cut them and trim the edge afterwards.", "Tabs"],
  ['On the flat floor "Ø3" takes passes 0.02 mm apart, not the 1.2 mm of its cutting settings, to keep the ridges between them to 0.01 mm.', "Passes"],
  ["No end mill is chosen, so the V-bit clears the pocket's flat floor on its own, which takes much longer.", "Slower floor"],
  ["The plug's narrow ridges and corner edges are cut back along 3 mm, by up to 0.1 mm, to leave room for glue.", "Room for glue"],
  ["The pocket is 6 mm deep and the stock 5 mm thick, so its shapes are cut right through as holes.", "Cut through"],
  ["The first 1 mm are cut above the stock's surface. The tool travels 6 mm above the surface.", "Above the surface"],
  ["The tool's centre goes to the edge of the area, so it cuts up to 3 mm beyond it.", "Past the area"],
  ["The depth is that of the drill's point: the hole is full width down to 4.1 mm.", "Hole depth"],
  ["The depth is that of the full width: the drill's point goes on to 5.9 mm.", "Hole depth"],
  ["All 3 mm are cut above the stock's surface, and the cut ends 1 mm above it. The tool travels 9 mm above the surface.", "Above the surface"],
  ['"Ø3×12 Drill S3.175" drills 1 mm at a time, its depth per pass, and lifts out of the hole between to clear the chips.', "Pecking"],
  ['"60°" bevels 1.2 mm from one track, so this 3 mm bevel is cut in 3 layers, 6 times round each outline.', "Layers"],
];

describe("the kind of a file's message", () => {
  it.each(SAID_CHECKS)("knows the check %s", (sentence, title) => {
    expect(kindOf(sentence, CHECKS, OTHER_CHECK).title).toBe(title);
    // Not taken for a routine note as well.
    expect(kindOf(sentence, NOTES, OTHER_NOTE)).toBe(OTHER_NOTE);
  });

  it.each(SAID_NOTES)("knows the note %s", (sentence, title) => {
    expect(kindOf(sentence, NOTES, OTHER_NOTE).title).toBe(title);
    expect(kindOf(sentence, CHECKS, OTHER_CHECK)).toBe(OTHER_CHECK);
  });

  it("knows a sentence of a joined file, after its step's name", () => {
    expect(kindOf(bare("Drilling 1: One of the shapes is bent round its centre of area, so its hole lands outside it."), CHECKS, OTHER_CHECK).title).toBe(
      "A hole lands outside its shape",
    );
    expect(kindOf('Outline: 4 tabs 4 mm wide and 1 mm thick are left across the cut.', NOTES, OTHER_NOTE).title).toBe("Tabs");
  });

  it("takes a step's name off whatever its sentence begins with, given the names", () => {
    const names = ["Pocket", "Pocket 1"];
    expect(bare('Pocket 1: 5 mm² of the shapes is not cut: "T" rounds inside corners.', names)).toBe('5 mm² of the shapes is not cut: "T" rounds inside corners.');
    expect(bare('Pocket 1: "T" (3 mm) is too wide to fit anywhere in the pocket, so it is not used.', names)).toBe(
      '"T" (3 mm) is too wide to fit anywhere in the pocket, so it is not used.',
    );
    // A sentence's own colon is left, with or without the names.
    const own = '14 mm² of the shapes is not cut: "Ø6" rounds inside corners.';
    expect(bare(own, names)).toBe(own);
    expect(bare(own)).toBe(own);
    expect(bare('The parts cannot follow the drawing exactly: "Ø6" rounds every corner.')).toBe('The parts cannot follow the drawing exactly: "Ø6" rounds every corner.');
    // A name with a colon of its own, or a long one, is taken off whole.
    const long = "A very long name for an outline that goes on and on past sixty letters";
    expect(bare("Step 1: Outline: Put a spoilboard under the stock.", ["Step 1: Outline"])).toBe("Put a spoilboard under the stock.");
    expect(bare(`${long}: The depth is that of the full width.`, [long])).toBe("The depth is that of the full width.");
    // The same sentence of two steps is said once.
    const twice = byKind(['Pocket 1: "T" finds nothing left to cut in the pocket, so it is not used.', 'Pocket: "T" finds nothing left to cut in the pocket, so it is not used.'], CHECKS, OTHER_CHECK, false, names);
    expect(twice).toHaveLength(1);
    expect(twice[0].sentences).toHaveLength(1);
  });
});

describe("messages by kind", () => {
  it("puts sentences of one kind under one title, each once, in the order they come", () => {
    const groups = byKind(
      [
        "Pocket 1: Some of the shapes lie outside the stock, and the tool cuts there too.",
        "The insert overlaps the base board by 8 mm²: it will not go in without trimming.",
        "Pocket 2: Some of the shapes lie outside the stock, and the tool cuts there too.",
        "Some of the shapes lie outside the stock, and the tool cuts there too.",
      ],
      CHECKS,
      OTHER_CHECK,
    );
    expect(groups.map((g) => g.title)).toEqual(["Shapes outside the stock", "The insert does not fit"]);
    expect(groups[0].sentences).toEqual(["Some of the shapes lie outside the stock, and the tool cuts there too."]);
  });

  it("gathers unknown sentences under one mark, or lets each stand under its own words", () => {
    const texts = ["Something new.", "Something else."];
    expect(byKind(texts, CHECKS, OTHER_CHECK).map((g) => g.title)).toEqual(["Check"]);
    expect(byKind(texts, CHECKS, OTHER_CHECK, true).map((g) => g.title)).toEqual(texts);
  });

  it("counts a file's checks as the lines its card shows", () => {
    expect(checkCount([])).toBe(0);
    expect(checkCount(["One of the shapes is not a circle: it is drilled at its centre of area, 3 mm wide.", "Something new."])).toBe(2);
    expect(checkCount(["An open line is left out: x.", "3 open lines are left out: x."])).toBe(1);
  });
});

describe("the sentences that say where the work origin is", () => {
  it("are kept whole by bare()", () => {
    for (const said of [
      "Check that the board is 4 mm thick, as Z0 is on the bed under it and every depth counts on that thickness.",
      "Cut the board to exactly 40 × 30 mm, as the work origin is its top right corner.",
    ])
      expect(bare(said)).toBe(said);
  });
});
