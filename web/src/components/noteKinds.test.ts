import { describe, expect, it } from "vitest";
import { CHECKS, NOTES, OTHER_CHECK, OTHER_NOTE, bare, byKind, checkCount, isCutFree, isCutThrough, kindOf, splitChecks } from "./noteKinds";
import { KINDS, OTHER } from "./BeforeCut";
import { cleanStatus } from "./fileStatus";

// Sentences as the core writes them (crates/inlay-core/src/build/ and timeline.rs).
const SAID_CHECKS: [string, string][] = [
  ["An open line is left out: only a contour can run along it.", "Open lines left out"],
  ["3 open lines are left out: only a contour can run along them.", "Open lines left out"],
  ["About 12 mm of the design is too narrow for the plug to seat: it goes in by 2 mm. These parts are marked on the drawing.", "Too narrow for the plug"],
  ["Some of the shapes lie outside the stock, and the tool cuts there too. Keep clamps, stops and pins out of its way.", "Shapes outside the stock"],
  ['The flute length of "V-bit" is unknown, so the depth could not be checked against it.', "Flute length unknown"],
  ['"Ø6" (6 mm) is too wide to fit anywhere in the pocket, so it is not used.', "A tool is not used"],
  ['"Ø3" finds nothing left to cut in the pocket after the tools before it, so it is not used. Put larger tools first.', "A tool is not used"],
  ['The parts cannot follow the drawing exactly: "Ø3" rounds every corner to its 1.5 mm radius and cannot enter anything narrower than 3 mm, which leaves out 2 mm² and adds 1 mm². What is cut is dashed on the drawing.', "Not cut as drawn"],
  ['14 mm² of the shapes is not cut: "Ø6" rounds inside corners to its 3 mm radius and cannot enter anything narrower than 6 mm. What is cut is dashed on the drawing.', "Not cut as drawn"],
  ["The insert overlaps the stock by 8 mm²: it will not go in without trimming.", "The insert does not fit"],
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
  // Tabs placed, edges kept free, and what of the tabs a cut leaves (crates/inlay-core/src/build/).
  ["A tab is cut into by the cut beside it.", "Tabs"],
  ["3 tabs are cut into by the cut beside them.", "Tabs"],
  ["No tabs are left: the outlines are kept free of them.", "Tabs"],
  ["A placed tab is on a cut that leaves no tabs.", "Tabs"],
  ["2 placed tabs are on cuts that leave no tabs.", "Tabs"],
  ["A part is held by one tab only.", "Tabs"],
  ["3 parts are held by one tab only.", "Tabs"],
  ["An outline has no room for the tool between its tabs, so none are left on it.", "Tabs"],
  ["2 outlines have no room for the tool between their tabs, so none are left on them.", "Tabs"],
  ["A placed tab is on a shape this step no longer cuts, or past the end of its outline: place it again.", "Tabs"],
  ["2 placed tabs are on shapes this step no longer cuts, or past the ends of their outlines: place them again.", "Tabs"],
  ["A placed tab is too far from the cut to be left: place it again.", "Tabs"],
  ["2 placed tabs are too far from the cut to be left: place them again.", "Tabs"],
  ["A stretch kept free of tabs is on a shape this step no longer cuts, or past the end of its outline: set it again.", "Tabs"],
  ["2 stretches kept free of tabs are too far from the cut: set them again.", "Tabs"],
  ['The pocket of "Star" is cut later in the list, so there is nothing to glue into yet. Move this step below it.', "Glued in before its pocket"],
  ["It rests 0.4 mm higher than designed: something on the stock holds it up.", "Sits higher than designed"],
  ['Nothing of "Star" stands more than 0.5 mm above the surface any more: there is nothing to saw off.', "Nothing to saw off"],
  ['"Ø3" is plunged straight down, which only an end mill that cuts at its centre can do. The holes have a flat floor.', "Needs an end mill that cuts at its centre"],
  ["The drill's point is 0.9 mm long, so a hole this shallow never gets as wide as the drill.", "Not drilled to full width"],
  ["The material stands 1 mm above the surface where this facing cuts, but its first pass starts 1 mm below it: the tool would go 2 mm into the material at once.", "The facing starts in the material"],
  // A bevel along part of a rim, whose end the bit stops short of.
  ["3 mm² of the bevel of shape 12 is left at its ends, up to 0.4 mm of material: the bit stops short so as not to cut into the part past the end of the bevel.", "Left in the corners"],
  ["1.2 mm² of the rounding of shape 13 is left at its end, up to 0.2 mm of material: the bit stops short so as not to cut into the part past the end of the rounding.", "Left in the corners"],
  // A tied chamfer's round bit in the corners of an edge (slice 3.6's mends).
  ["2.4 mm² of the bevel of shape 13 is left in its corners, up to 0.8 mm of material: a round bit does not reach into a corner.", "Left in the corners"],
  ["0.6 mm² of the rounding of shape 9 is left in its corners, up to 0.3 mm of material: a round bit does not reach into a corner.", "Left in the corners"],
  // Checked on the bar as a file above cuts it that is not to be run (crates/inlay-core/src/timeline/not_run.rs).
  ['"Lathe profile 1" above has a problem, and this step was checked as if its file had been cut. Mend that step first.', "A step above has a problem"],
  ['"Lathe profile 1" and "Part off" above have problems, and this step was checked as if their files had been cut. Mend those steps first.', "A step above has a problem"],
  // Checked on the bar as a step above cuts it whose file this one is not part of (crates/inlay-core/src/timeline).
  ['"Lathe profile 1" above is not in this file, and this step was checked as if it had been cut. Run its file first.', "A step above is cut first"],
  ['"Lathe profile 1" and "Part off" above are not in this file, and this step was checked as if they had been cut. Run their files first.', "A step above is cut first"],
  // What the simulation finds cut free, of the stock and of a board of its own (crates/inlay-core/src/sim/mod.rs, slice 4.0).
  ["One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm: it is loose once cut and can be thrown by the tool.", "Cut free"],
  ["2 pieces are cut free, the largest about 3.6 by 3.7 mm, with its middle at X 1.8 Y 1.8 mm on its board: they are loose once cut and can be thrown by the tool.", "Cut free"],
  ['The part "bracket.step" is cut free, about 40 by 30 mm, with its middle at X 20 Y 15 mm: it is loose once cut and can be thrown by the tool.', "Cut free"],
  ['The parts "a.step" and "b.step" are cut free together, about 40 by 30 mm, with its middle at X 25 Y 20 mm: they are loose once cut and can be thrown by the tool.', "Cut free"],
  ['The part "a.step" is cut free, about 40 by 30 mm, with its middle at X 25 Y 20 mm: it is loose once cut and can be thrown by the tool. One more piece is cut free, about 3 by 2 mm, with its middle at X 1 Y 1 mm: it is loose once cut and can be thrown by the tool.', "Cut free"],
  ['3 more pieces are cut free, the largest about 3 by 2 mm, with its middle at X 1 Y 1 mm: they are loose once cut and can be thrown by the tool.', "Cut free"],
  // A step tied to the model that cuts into a part, found as the stock is taken through the list (crates/inlay-core/src/timeline.rs, slice 4.2).
  ['Cuts into the part "block.step": up to 4 mm deep, the deepest at X 35.1 Y 13.2 mm, over about 12.29 mm².', "Cut into the part"],
  ['Cuts into the part "bracket "B".step": up to 0.07 mm deep, the deepest at X 2 Y 0.1 mm, over about 0.01 mm².', "Cut into the part"],
  // A lathe profile with much left for its finish (crates/inlay-core/src/build/lathe/at_once.rs).
  ['2 mm is left for the finish, more than the 0.3 mm "6 mm" goes down at a time: at a small step of the part it may take more than that at once. Leave 0.3 mm or less for the finish.', "The finish may cut deeper than its row"],
  // A Facing that cuts into a part, with the depth that stays clear of it, and at a slant without.
  ['Cuts into the part "Block": up to 1 mm deep, the deepest at X 35.1 Y 13.2 mm, over about 12.29 mm². A depth of 6 mm stays clear of it.', "Cut into the part"],
  ['Cuts into the part "Block": up to 1 mm deep, the deepest at X 35.1 Y 13.2 mm, over about 12.29 mm².', "Cut into the part"],
];

const SAID_NOTES: [string, string][] = [
  ['"Ø3" runs its Face finish row: 18000 rpm, feed 250 mm/min, 1 mm per pass.', "Cutting settings"],
  ['"Ø3" removes only 0.4 mm² of the pocket. The V-bit could do that without the extra tool change.', "Tool barely used"],
  ["The inserts are mirrored: glue them in face down.", "Mirrored"],
  ["The plug is mirrored: glue it in face down, then saw or plane off the backer, 1.5 mm above the surface.", "Mirrored"],
  ['"Big 6 mm" cuts the inserts out. Below the first 2.5 mm it leaves inward corners rounded to 2.25 mm.', "Inserts cut out"],
  ["4 tabs 4 mm wide and 1 mm thick hold the inserts to their board. Cut them and sand the edge flush before fitting.", "Tabs"],
  ["4 tabs 4 mm wide and 1 mm thick are left across the cut. Cut them and trim the edge afterwards.", "Tabs"],
  // One tab, said in the singular (crates/inlay-core/src/build/).
  ["1 tab 4 mm wide and 1 mm thick is left across the cut. Cut it and trim the edge afterwards.", "Tabs"],
  ["1 tab 4 mm wide and 1 to 1.5 mm thick holds the insert to its board. Cut it and sand the edge flush before fitting.", "Tabs"],
  ["1 tab 4 mm wide and 1 mm thick holds the plug to its board. Cut it and trim the edge before use.", "Tabs"],
  ['On the flat floor "Ø3" takes passes 0.02 mm apart, not the 1.2 mm of its cutting settings, to keep the ridges between them to 0.01 mm.', "Passes"],
  ["No end mill is chosen, so the V-bit clears the pocket's flat floor on its own, which takes much longer.", "Slower floor"],
  ["The plug's narrow ridges and corner edges are cut back along 3 mm, by up to 0.1 mm, to leave room for glue.", "Room for glue"],
  ["The pocket is 6 mm deep and the stock 5 mm thick, so its shapes are cut right through as holes.", "Cut through"],
  ["The first 1 mm are cut above the stock's surface. The tool travels 6 mm above the surface.", "Above the surface"],
  ["The tool's centre goes to the edge of the area, so it cuts up to 3 mm beyond it.", "Past the area"],
  ["The tool's centre goes 1 mm past the edge of the area, so it cuts up to 4 mm beyond it.", "Past the area"],
  ["The tool stays inside the area: nothing beyond it is cut, and its corners are left round to 3 mm.", "Inside the area"],
  ["The tool stays on the stock: it leaves the stock's corners uncut, round to 3 mm.", "Inside the area"],
  ["The material standing above the surface is left in the corners of the area, and wherever it reaches beyond the area.", "Inside the area"],
  ["The depth is measured to the drill's point: the hole is full width down to 4.1 mm.", "Hole depth"],
  ["The depth is measured to the full width: the drill's point goes on to 5.9 mm.", "Hole depth"],
  ["All 3 mm are cut above the stock's surface, and the cut ends 1 mm above it. The tool travels 9 mm above the surface.", "Above the surface"],
  ['"Ø3×12 Drill S3.175" drills 1 mm at a time, its depth per pass, and lifts out of the hole between to clear the chips.', "Pecking"],
  ['"60°" bevels 1.2 mm from one track, so this 3 mm bevel is cut in 3 layers, 6 times round each outline.', "Layers"],
  // The walls' finishing pass in steps (crates/inlay-core/src/build/): not taken for pecking by its "at a time".
  ['"Ø3.175×22 1F Downcut" finishes the walls 0.62 mm at a time: the 0.4 mm it takes off them is more than a tenth of its 3.175 mm width.', "Walls finished in steps"],
  ['"Ø1" finishes the walls 1 mm at a time: the 0.2 mm it takes off them is more than a tenth of its 1 mm width.', "Walls finished in steps"],
  // A step tied to the model generated again after its shapes changed (crates/inlay-core/src/heights.rs, slice 3.8).
  ["Since it was last generated: shape 13 is cut 6 mm deep, was 5; shape 9 starts 1 mm deeper.", "Changed since last generated"],
  ["Since it was last generated: shape 12 now goes right through, was 16 mm deep.", "Changed since last generated"],
  ["Since it was last generated: shape 10 has nothing to cut now.", "Changed since last generated"],
  // The stock made of another thickness since, said by the core in the same note or in one of its own.
  ["Since it was last generated: the stock is 20 mm thick, was 18; shape 12 now goes right through, was 16 mm deep.", "Changed since last generated"],
  ["The stock is 20 mm thick, was 18.", "Changed since last generated"],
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
    // Nor is one in a mill's name taken for a step's.
    const mill = '2 mm is left for the finish, more than the 0.3 mm "T1: Flat" goes down at a time: at a small step of the part it may take more than that at once.';
    expect(bare(mill)).toBe(mill);
    expect(bare(`Lathe 1: ${mill}`, ["Lathe 1"])).toBe(mill);
    // A name with a colon of its own, or a long one, is taken off whole.
    const long = "A very long name for an outline that goes on and on past sixty letters";
    expect(bare("Step 1: Outline: Put a spoilboard under the stock.", ["Step 1: Outline"])).toBe("Put a spoilboard under the stock.");
    expect(bare(`${long}: The depth is measured to the full width.`, [long])).toBe("The depth is measured to the full width.");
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
        "The insert overlaps the stock by 8 mm²: it will not go in without trimming.",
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

  it("counts a piece cut free as a check of its own, and leaves what to do before cutting as it was", () => {
    const freed = "One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm: it is loose once cut and can be thrown by the tool.";
    const many = "12 pieces are cut free, the largest about 3 by 2 mm, with its middle at X 1 Y 1 mm: they are loose once cut and can be thrown by the tool.";
    expect(checkCount([freed])).toBe(1);
    expect(checkCount([freed, many])).toBe(1);
    expect(checkCount(["The outlines are too short for tabs, so none are left.", freed])).toBe(2);
    expect(cleanStatus(checkCount([freed])).text).toBe("▲ 1 thing to check. The simulation found no problems.");
    // The line of what to do, from the step's own shapes, is no check.
    const tape = "Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass.";
    expect(kindOf(tape, CHECKS, OTHER_CHECK)).toBe(OTHER_CHECK);
    expect(kindOf(freed, KINDS, OTHER).title).toBe("Before cutting");
  });

  it("tells what the simulation says of pieces cut free from every other sentence, also after a step's name", () => {
    const freed = "One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm: it is loose once cut and can be thrown by the tool.";
    expect(isCutFree(freed)).toBe(true);
    expect(isCutFree(`Outline: ${freed}`)).toBe(true);
    expect(isCutFree("3 pieces are cut free, the largest about 3 by 2 mm, with its middle at X 1 Y 1 mm on its board: they are loose once cut and can be thrown by the tool.")).toBe(true);
    expect(isCutFree("The material stands 1 mm above the surface where this facing cuts, but its first pass starts 1 mm below it: the tool would go 2 mm into the material at once.")).toBe(false);
    expect(isCutFree("Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass.")).toBe(false);
    for (const [sentence, title] of SAID_CHECKS) expect(isCutFree(sentence)).toBe(title === "Cut free");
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

// Sentences of steps tied to the model, as the core writes them (crates/inlay-core/src/build/, heights.rs).
const TIED_CHECKS: [string, string][] = [
  ["Shape 14 has nothing to cut: its floor is not below its top. It is left out.", "Nothing to cut"],
  ["Shape 12 has nothing to cut: it begins at the stock's bottom. It is left out.", "Nothing to cut"],
  ["Leaving 1 mm above the floor leaves nothing of shape 14 to cut: it is 1 mm from its top to its floor. It is left out.", "Nothing to cut"],
  ["Shape 12 reaches past the edge of the stock: what of it lies outside it is not cut.", "Shapes outside the stock"],
  ["Shapes 10 and 12 reach past the edge of the stock: what of them lies outside it is not cut.", "Shapes outside the stock"],
  ["Nothing is left of shape 10 once it is kept within the stock and the part's outline and off the other parts, so it is not cut.", "Shapes outside the stock"],
  ["Nothing of shape 10 lies within the stock, so it is not cut.", "Shapes outside the stock"],
  ["The centre of shape 13 lies outside the stock, so it is not drilled. It is left out.", "Shapes outside the stock"],
  ['No end mill of the step fits in shape 13, so it is not cut: the smallest, "Ø8", is 8 mm wide.', "No tool fits a shape"],
  ["Of shape 13, the part's outline, an area lies wholly under another part, so it is not cut. It is left out.", "Nothing to cut"],
  [`No end mill of the step fits in an area of shape 13, the part's outline, 5 mm deep, so it is not cut: the smallest, "Ø8", is 8 mm wide.`, "No tool fits a shape"],
  [`The radius of "Ø6" is 3 mm, and Clear round the part is only 2 mm at shape 13, the part's outline: the tool leaves material on the part where its open edges meet its walls. Set Clear round the part to at least the radius, or choose a smaller tool.`, "Short of an open edge"],
  ['The radius of "Ø6" is 3 mm, and shape 10 runs only 2 mm past the part\'s open edges: the tool leaves material on the part where those edges meet its walls. Write the part\'s shapes anew for the tool (in Edit, with the part selected: Its file, Write the shapes anew), or choose a smaller one.', "Short of an open edge"],
  ['The radius of "Ø6" is 3 mm, and the stock\'s edge or another part leaves shape 10 less than that past the part\'s open edges: the tool leaves material on the part where those edges meet its walls. Move the part further from them, or choose a smaller tool.', "Short of an open edge"],
  ['Shape 13 is a hole wider than "Ø3×12 Drill S3.175", which is 3 mm: it comes out 3 mm wide.', "Not drilled as wide as drawn"],
  ['Shapes 13 and 16 are holes wider than "Ø3", which is 3 mm: they come out 3 mm wide.', "Not drilled as wide as drawn"],
  ["Shape 16 ends in a point whose depth is not known: the drill's tip goes down to where the hole's full width ends, 6 mm deep, and no further.", "Not drilled to its point"],
  ['"Ø3" leaves a flat floor in shape 16 where its full width ends, 6 mm deep: the point below it is not cut.', "Not drilled to its point"],
  ['The point of "Ø3 Drill" is blunter than that of shape 16: so as not to cut the hole\'s sides wider, it stops 0.2 mm short of where it is to end, above the hole\'s point, at 6.1 mm deep.', "Not drilled to its point"],
  ['Shape 17 has a flat floor, and "Ø3 Drill" leaves a point in it: its full width ends 0.9 mm above the floor. An end mill plunged cuts it flat.', "A point in a flat hole"],
  ['Shapes 17 and 18 have a flat floor, and "Ø3 Drill" leaves a point in them: its full width ends 0.9 mm above their floors. An end mill plunged cuts them flat.', "A point in a flat hole"],
];

const TIED_NOTES: [string, string][] = [
  ["Shape 13 is cut right through the stock, as it goes through the part.", "Cut through"],
  ["Shapes 11 and 13 are cut right through the stock, as they go through the part.", "Cut through"],
  ["No tabs are left: they hold what is cut right through, and nothing is.", "Tabs"],
  ["Shape 16 is drilled to its point, 6.2 mm deep.", "Hole depth"],
  ['Shape 16 is drilled to 1 mm above its point, 5.2 mm deep. The point of "Ø3 Drill" is sharper than the hole\'s, so its full width ends 0.1 mm higher than the hole\'s.', "Hole depth"],
];

describe("the kind of a message of a step tied to the model", () => {
  it.each(TIED_CHECKS)("knows the check %s", (sentence, title) => {
    expect(kindOf(sentence, CHECKS, OTHER_CHECK).title).toBe(title);
    expect(kindOf(sentence, NOTES, OTHER_NOTE)).toBe(OTHER_NOTE);
  });

  it.each(TIED_NOTES)("knows the note %s", (sentence, title) => {
    expect(kindOf(sentence, NOTES, OTHER_NOTE).title).toBe(title);
    expect(kindOf(sentence, CHECKS, OTHER_CHECK)).toBe(OTHER_CHECK);
  });

  it("does not take a drawn step's messages for a tied one's", () => {
    for (const [sentence, title] of SAID_CHECKS) expect(kindOf(sentence, CHECKS, OTHER_CHECK).title).toBe(title);
    for (const [sentence, title] of SAID_NOTES) expect(kindOf(sentence, NOTES, OTHER_NOTE).title).toBe(title);
  });
});

describe("the checks written out as lines where there is room for them (Export)", () => {
  const into = 'Cuts into the part "Block": up to 0.2 mm deep, the deepest at X 35.1 Y 13.2 mm, over about 12.29 mm².';
  const freed = 'The part "Block" is cut free, about 40 by 30 mm, with its middle at X 25 Y 20 mm: it is loose once cut and can be thrown by the tool.';
  const other = "An open line is left out: only a contour can run along it.";

  it("are a cut into a part and a piece cut free; the rest stay marks", () => {
    expect(splitChecks([other, into, freed])).toEqual({ lines: [into, freed], marks: [other] });
    expect(splitChecks([other])).toEqual({ lines: [], marks: [other] });
    expect(splitChecks([])).toEqual({ lines: [], marks: [] });
  });

  it("are found after a step's name too", () => {
    expect(splitChecks([`Pocket: ${freed}`], ["Pocket"]).lines).toHaveLength(1);
  });

  it("have the cut free of every form said once as one check: a part, parts together, other pieces beside them", () => {
    const together = 'The parts "a.step" and "b.step" are cut free together, about 40 by 30 mm, with its middle at X 25 Y 20 mm: they are loose once cut and can be thrown by the tool.';
    const both = `${freed} One more piece is cut free, about 3 by 2 mm, with its middle at X 1 Y 1 mm: it is loose once cut and can be thrown by the tool.`;
    for (const text of [freed, together, both, "One piece is cut free, about 3 by 2 mm, with its middle at X 1 Y 1 mm: it is loose once cut and can be thrown by the tool.", "3 pieces are cut free, the largest about 3 by 2 mm, with its middle at X 1 Y 1 mm on its board: they are loose once cut and can be thrown by the tool."]) {
      expect(isCutFree(text), text).toBe(true);
      expect(checkCount([text]), text).toBe(1);
    }
    expect(isCutFree("Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass.")).toBe(false);
  });
});

describe("the cut free of every sentence the core writes, and of no other", () => {
  const tail = "about 3 by 2 mm, with its middle at X 1 Y 1 mm: it is loose once cut and can be thrown by the tool.";
  const said = [
    `One piece is cut free, ${tail}`,
    `3 pieces are cut free, the largest ${tail}`,
    `The part "a.step" is cut free, ${tail}`,
    `The parts "a" and "b" are cut free together, ${tail}`,
    `The parts "a", "b" and "c" are cut free together, ${tail}`,
    `A piece of the part "a.step" is cut free, ${tail}`,
    `2 pieces of the part "a.step" are cut free, the largest ${tail}`,
    `4 pieces of the parts "a" and "b" are cut free, the largest ${tail}`,
    `The part "a" is cut free, ${tail} A piece of the part "b" is cut free, ${tail} One more piece is cut free, ${tail}`,
    `The part "a" is cut free, ${tail} 3 more pieces are cut free, the largest ${tail}`,
    `The part "Bracket \"B\"" is cut free, ${tail}`,
  ];

  it("are each a piece cut free, one check, also after a step's name", () => {
    for (const text of said) {
      expect(isCutFree(text), text).toBe(true);
      expect(kindOf(bare(text), CHECKS, OTHER_CHECK).title, text).toBe("Cut free");
      if (/^[A-Z]/.test(text)) expect(isCutFree(`Pocket: ${text}`), text).toBe(true);
      expect(checkCount([text]), text).toBe(1);
    }
  });

  it("is not any other sentence that has the words in it", () => {
    for (const text of ["The tab is cut free, thin enough.", "A tab is cut free, so it holds nothing.", "Holding what the cut free, the tool stops.", `Part "a" is cut free, about 3 mm`, "Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass."]) {
      expect(isCutFree(text), text).toBe(false);
    }
  });
});

describe("the cut free, word for word from the core's own tests (crates/inlay-core/src/timeline.rs)", () => {
  const L = "it is loose once cut and can be thrown by the tool.";
  const T = "they are loose once cut and can be thrown by the tool.";
  const CORE = [
    `The part "a.step" is cut free, about 40 by 10 mm, with its middle at X 20 Y 5 mm: ${L} 2 more pieces are cut free, the largest about 5 by 10 mm, with its middle at X 52.5 Y 5 mm: ${T}`,
    `The part "b.step" is cut free, about 5 by 10 mm, with its middle at X 52.5 Y 5 mm: ${L} One more piece is cut free, about 40 by 10 mm, with its middle at X 20 Y 5 mm: ${L}`,
    `The parts "a.step" and "b.step" are cut free together, about 40 by 10 mm, with its middle at X 20 Y 5 mm: ${T}`,
    `The parts "a", "b" and "c" are cut free together, about 40 by 10 mm, with its middle at X 20 Y 5 mm: ${T}`,
    `2 pieces of the part "a.step" are cut free, the largest about 40 by 10 mm, with its middle at X 20 Y 5 mm: ${T} One more piece is cut free, about 3 by 10 mm, with its middle at X 61.5 Y 5 mm: ${L}`,
    `A piece of the part "a.step" is cut free, about 40 by 10 mm, with its middle at X 20 Y 5 mm: ${L}`,
    // A piece that is of several parts: "the parts" after "of", the singular and the plural after the same pattern.
    `A piece of the parts "a.step" and "b.step" is cut free, about 40 by 10 mm, with its middle at X 20 Y 5 mm: ${L}`,
    `3 pieces of the parts "a.step", "b.step" and "c.step" are cut free, the largest about 40 by 10 mm, with its middle at X 20 Y 5 mm: ${T}`,
    `One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm: ${L}`,
    `2 pieces are cut free, the largest about 3.6 by 3.7 mm, with its middle at X 1.8 Y 1.8 mm on its board: ${T}`,
  ];

  it("are each one check named Cut free, a string of several of them too", () => {
    for (const text of CORE) {
      expect(isCutFree(text), text).toBe(true);
      expect(kindOf(bare(text), CHECKS, OTHER_CHECK).title, text).toBe("Cut free");
      expect(checkCount([text]), text).toBe(1);
    }
  });
});

describe("a piece that a second chuck alone holds, word for word from the core's own tests", () => {
  const alone = `The bar is cut through: the second chuck alone holds the piece from 50 mm from the jaws' tips on, with "part2.step" in it, and nothing drives that piece.`;

  it("is a check of its own, written out as a line, and not one of a piece cut free", () => {
    for (const text of [alone, `Pocket: ${alone}`]) {
      expect(kindOf(bare(text), CHECKS, OTHER_CHECK).title).toBe("Nothing drives a piece");
      expect(isCutThrough(text)).toBe(true);
      expect(isCutFree(text)).toBe(false);
      expect(splitChecks([text]).lines).toEqual([text]);
    }
    expect(isCutThrough("One piece is cut free, about 3 by 2 mm, with its middle at X 1 Y 1 mm: it is loose once cut and can be thrown by the tool.")).toBe(true);
    expect(isCutThrough("The bar stands thin there.")).toBe(false);
  });
});
