import { describe, expect, it } from "vitest";
import type { Design, DesignRegion, Feature, ShapeCut, Step } from "../core/types";
import { cutRow, cutsHeading, cutTable, deepestCut, heightsWords, ownWords, sayingsByShape, shapeRow, shapesNamed, widestMost } from "./cuts";

const cut = (extra: Partial<ShapeCut>): ShapeCut => ({ shape: 13, start: 0, depth: 5, through: false, ...extra });
const feature = (extra: Partial<Feature> = {}): Feature => ({ model: 1, key: "k", kind: "area", floor: 7, ...extra });

describe("what a tied step cuts of a shape, in a row", () => {
  it("is from where to where, mm below the surface, or through", () => {
    expect(heightsWords(cut({ start: 2, depth: 5 }))).toBe("2 to 5 mm");
    expect(heightsWords(cut({ start: 0, depth: 6.123 }))).toBe("0 to 6.12 mm");
    expect(heightsWords(cut({ start: 0, depth: null, through: true }))).toBe("through");
    expect(heightsWords(cut({ start: 11, depth: null, through: true }))).toBe("11 mm to through");
    expect(cutRow(cut({ start: 6, depth: 11 }), feature({ top: 12 }), "pocket", 18)).toEqual({ shape: 13, text: "6 to 11 mm" });
    expect(cutRow(cut({ side: "outside", depth: null, through: true }), feature({ kind: "outline", floor: 0 }), "contour", 18)).toEqual({ shape: 13, text: "through", title: "The tool runs outside its outline." });
  });

  it("says when its start is above the part's wood, where wood may be left on the floor round it, and by how much", () => {
    // The part's wood begins 6 mm down; a step leaves 1 mm on the floor round it.
    expect(cutRow(cut({ start: 5, depth: 11 }), feature({ top: 12 }), "pocket", 18)).toEqual({
      shape: 13,
      text: "5 to 11 mm",
      title: "Starts 1 mm above the part's material: what may be left on the floor round it.",
    });
  });

  it("says when there is nothing to cut, with the core's reason behind it", () => {
    const why = "Leaving 1 mm above the floor leaves nothing of shape 14 to cut: it is 1 mm from its top to its floor.";
    expect(cutRow(cut({ shape: 14, nothingToCut: why }), feature(), "pocket", 18)).toEqual({ shape: 14, text: "nothing to cut", title: why, nothing: true });
  });

  it("is a hole's width and how it ends, for a drilling, and of a point says it is the tip", () => {
    expect(cutRow(cut({ depth: null, through: true }), feature({ floor: 0, hole: { diameter: 6, end: "through" } }), "drill", 18).text).toBe("Ø 6, through");
    expect(cutRow(cut({ start: 7, depth: null, through: true }), feature({ floor: 0, top: 11, hole: { diameter: 6, end: "through" } }), "drill", 18).text).toBe("Ø 6, 7 mm to through");
    // The cylinder ends 16 mm deep; the point 16.6 mm.
    expect(cutRow(cut({ depth: 16.6 }), feature({ kind: "hole", floor: 2, hole: { diameter: 3, end: "point", angle: 118, tip: 1.4 } }), "drill", 18)).toEqual({
      shape: 13,
      text: "Ø 3, point 118°, tip 16.6 mm",
      title: "From 0 mm down to the point, 16.6 mm deep. Full width to 16 mm.",
    });
    expect(cutRow(cut({ depth: 5 }), feature({ floor: 13, hole: { diameter: 6, end: "flat" } }), "drill", 18).text).toBe("Ø 6, 0 to 5 mm");
  });

  it("is a bevel's width and the V-bit that cuts it, or a rounding's radius, for a chamfer", () => {
    const bevel = feature({ kind: "edge", edge: { side: "outside", width: 1.5, angle: 45 } });
    expect(cutRow(cut({ width: 1.5, depth: null, side: "outside" }), bevel, "chamfer", 18)).toEqual({
      shape: 13,
      text: "1.5 mm, V-bit 90°",
      title: "The material is cut away outside it. A bevel 45° off upright, as a V-bit of 90° cuts it.",
      width: { value: 1.5, typed: false, own: 1.5, ownIs: "Part's", rounded: false, rest: "V-bit 90°", most: { most: 18, by: "bottom" } },
    });
    expect(cutRow(cut({ width: 2, depth: null }), feature({ kind: "edge", edge: { side: "outside", width: 2, angle: 30 } }), "chamfer", 18).text).toBe("2 mm, V-bit 60°");
    const round = cutRow(cut({ start: 2, width: 3, depth: null }), feature({ kind: "edge", top: 16, edge: { side: "inside", width: 3, radius: 3 } }), "chamfer", 18);
    expect(round.text).toBe("r 3, 2 mm down");
    expect(round.width).toEqual({ value: 3, typed: false, own: 3, ownIs: "Part's", rounded: true, rest: "r 3, 2 mm down" });
  });

  it("of a bevel with a width typed, is as wide as typed, says so, and wider than the part's says it is asked for", () => {
    const bevel = feature({ kind: "edge", edge: { side: "outside", width: 1.5, angle: 45 } });
    const wider = cutRow(cut({ start: 1, width: 2.9, depth: null, side: "outside" }), bevel, "chamfer", 18);
    expect(wider.text).toBe("2.9 mm, V-bit 90°, 1 mm down");
    expect(wider.width).toEqual({ value: 2.9, typed: true, own: 1.5, ownIs: "Part's", rounded: false, rest: "V-bit 90°, 1 mm down", most: { most: 17, by: "bottom" } });
    expect(wider.title).toContain("Cut 2.9 mm wide, the width typed, wider than the part's 1.5: asked for, and no cut into the part.");
    const narrower = cutRow(cut({ width: 1, depth: null }), bevel, "chamfer", 18);
    expect(narrower.width).toMatchObject({ value: 1, typed: true, own: 1.5 });
    expect(narrower.title).toContain("Cut 1 mm wide, the width typed.");
    // The part's own to the thousandth is no width typed; a thousandth more is wider, as the core has it.
    expect(cutRow(cut({ width: 1.5004, depth: null }), bevel, "chamfer", 18).width?.typed).toBe(false);
    const hair = cutRow(cut({ width: 1.501, depth: null }), bevel, "chamfer", 18);
    expect(hair.width?.typed).toBe(true);
    expect(hair.title).toContain("wider than the part's 1.5: asked for");
    const hairOver = cutRow(cut({ width: 1.5 }), feature({ kind: "edge", edge: { side: "outside", width: 1.4996, angle: 45 } }), "chamfer", 18);
    expect(hairOver.width?.typed).toBe(false);
    expect(hairOver.title ?? "").not.toContain("wider");
    // No wider than the stock's longer side where the stock is known.
    expect(cutRow(cut({ width: 1.5, depth: null }), feature({ kind: "edge", edge: { side: "outside", width: 1.5, angle: 89.99 } }), "chamfer", 18, null, 120).width?.most).toEqual({ most: 120, by: "stock" });
    // An edge neither bevelled nor rounded has no field.
    expect(cutRow(cut({ width: 1, depth: null }), feature({ kind: "edge", edge: { side: "outside", width: 1 } }), "chamfer", 18).width).toBeUndefined();
  });

  it("of a hole, has its depth in a field, with its size before it and what the number is in the field's title", () => {
    const point = feature({ kind: "hole", floor: 2, hole: { diameter: 3, end: "point", angle: 118, tip: 1.4 } });
    const row = cutRow(cut({ depth: 16.6, end: 16.6 }), point, "drill", 18);
    expect(row.text).toBe("Ø 3, point 118°, tip 16.6 mm");
    expect(row.end).toEqual({ from: "Ø 3, to tip", value: 16.6, typed: false, own: 16.6, title: "Where the drill's point ends, mm below the top: the whole hole moves with it." });
    // Typed: the part's own beside it, and no word of the part's full width.
    const typed = cutRow(cut({ start: 2, depth: 15, end: 15, part: { start: 0, depth: 16.6, through: false }, partEnd: 16.6 }), point, "drill", 18);
    expect(typed.end).toMatchObject({ from: "Ø 3, 2 to tip", value: 15, typed: true, own: 16.6 });
    expect(typed.title).toBe("From 2 mm down to the point, 15 mm deep. Drilled to 15 mm, the depth typed.");
    const flat = cutRow(cut({ depth: 5, end: 5 }), feature({ kind: "hole", floor: 13, hole: { diameter: 6, end: "flat" } }), "drill", 18);
    expect(flat.end).toMatchObject({ from: "Ø 6, to", value: 5, title: "Where the hole's floor is, mm below the top: the drill's point goes past it." });
    const through = cutRow(cut({ depth: null, through: true, end: 18.5 }), feature({ kind: "hole", floor: 0, hole: { diameter: 6, end: "through" } }), "drill", 18);
    expect(through.end).toMatchObject({ value: 18.5, chip: { text: "through" }, title: "Where the hole's full width ends, mm below the top: the drill's point goes past it." });
    // Typed short of the bottom: not through.
    const short = cutRow(cut({ depth: 10, end: 10, part: { start: 0, depth: null, through: true }, partEnd: 18.5 }), feature({ kind: "hole", floor: 0, hole: { diameter: 6, end: "through" } }), "drill", 18);
    expect(short.end).toMatchObject({ value: 10, chip: { text: "not through", warn: true }, typed: true, own: 18.5 });
  });
});

/** A drawn square (0); the part's pocket (11), a way through (12), a lost shape (14), a shape of a part that is gone (15). */
const design: Design = {
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  regions: [
    { id: 0, outer: [], holes: [] },
    { id: 11, layer: 1, outer: [], holes: [], feature: feature({ top: 12 }) },
    { id: 12, layer: 1, outer: [], holes: [], feature: feature({ floor: 0, top: 7 }) },
    { id: 14, layer: 1, outer: [], holes: [], feature: feature({ lost: true }) },
    { id: 15, layer: 2, outer: [], holes: [], feature: feature({ model: 9 }) },
  ],
  models: [{ id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [0, 0], size: [80, 60, 12] }],
};

describe("a shape's row while what is cut of it is not known", () => {
  it("says what the shape is, and nothing that reads as a cut", () => {
    expect(shapeRow(11, design, 18)).toEqual({ shape: 11, text: "—", title: "The part's floor here: 11 mm below the surface." });
    expect(shapeRow(12, design, 18).title).toBe("The part's floor here: through the stock.");
    expect(shapeRow(14, design, 18)).toEqual({ shape: 14, text: "lost", title: "Not in the part as it stands now: cut by nothing.", lost: true });
    expect(shapeRow(15, design, 18)).toEqual({ shape: 15, text: "part gone", title: "Its part is no longer in the drawing: cut by nothing." });
    expect(shapeRow(0, design, 18).text).toBe("drawn shape");
    expect(shapeRow(99, design, 18).text).toBe("not in the drawing");
  });
});

describe("the table of a tied step", () => {
  const step = { regionIds: [11, 12], task: { type: "pocket" } } as unknown as Step;
  const cuts = { cuts: [cut({ shape: 11, start: 6, depth: 11 }), cut({ shape: 12, start: 11, depth: null, through: true })] };

  it("is the core's cuts for the project as it is, under the heading of what they are", () => {
    expect(cutTable(step, design, cuts, true, 18)).toEqual({
      heading: "mm below the top",
      rows: [
        { shape: 11, text: "6 to 11 mm" },
        { shape: 12, text: "11 mm to through" },
      ],
      dim: false,
      said: [],
    });
  });

  it("says how far a bevel along part of its rim runs, from the stretch of its ring", () => {
    const ring = [[0, 0], [60, 0], [60, 40], [0, 40]] as [number, number][];
    const along = (edge: Feature["edge"]): DesignRegion => ({ id: 30, layer: 1, outer: ring, holes: [], feature: feature({ kind: "edge", edge }) });
    const bevel = along({ side: "outside", width: 1.5, angle: 45, along: { from: 0, to: 1.5 } });
    const round = along({ side: "outside", width: 3, radius: 3, along: { from: 0.5, to: 1.25 } });
    const tied = { regionIds: [30], task: { type: "chamfer" } } as unknown as Step;
    const table = (region: DesignRegion) => cutTable(tied, { width: 60, height: 40, scale: 1, regions: [region] } as unknown as Design, { cuts: [cut({ shape: 30, width: region.feature!.edge!.width, depth: null })] }, true, 18);
    const [row] = table(bevel).rows;
    expect(row.text).toBe("1.5 mm, V-bit 90°, along 80 mm");
    expect(row.width?.rest).toBe("V-bit 90°, along 80 mm");
    expect(row.title).toContain("Along 80 mm of the rim only");
    expect(table(round).rows[0].text).toBe("r 3, along 40 mm");
    // A bevel all the way round says nothing of it.
    expect(table(along({ side: "outside", width: 1.5, angle: 45 })).rows[0].text).toBe("1.5 mm, V-bit 90°");
  });

  it("dims the cuts of the project as it was while those of the present one are awaited", () => {
    expect(cutTable(step, design, cuts, false, 18).dim).toBe(true);
  });

  it("before the first answer, says what the shapes are, under no heading", () => {
    expect(cutTable(step, design, null, false, 18)).toEqual({ heading: null, rows: [shapeRow(11, design, 18), shapeRow(12, design, 18)], dim: false, said: [] });
  });

  it("when the core refuses or fails, says what the shapes are, with what the core said", () => {
    const refused = cutTable(step, design, { refused: ["1 of its shapes is not in the part's new STEP file (shape 14): take it out, or choose another."] }, true, 18);
    expect(refused.heading).toBeNull();
    expect(refused.rows.map((r) => r.text)).toEqual(["—", "—"]);
    expect(refused.said).toEqual(["1 of its shapes is not in the part's new STEP file (shape 14): take it out, or choose another."]);
    expect(cutTable(step, design, { failed: 'operation "Pocket 1": depth must be greater than 0' }, true, 18).said).toEqual(['operation "Pocket 1": depth must be greater than 0']);
  });

  it("is headed by what a chamfer's and a drilling's rows are", () => {
    expect(cutTable({ ...step, task: { type: "chamfer" } } as unknown as Step, design, cuts, true, 18).heading).toBe("Edge");
    expect(cutTable({ ...step, task: { type: "drill" } } as unknown as Step, design, cuts, true, 18).heading).toBe("Hole");
  });
});

describe("how deep a tied step goes", () => {
  it("is its deepest cut, a cut right through past the bottom, leaving out what has nothing to cut", () => {
    expect(deepestCut([cut({ depth: 5 }), cut({ depth: 11 })], 18, 0.2)).toBe(11);
    expect(deepestCut([cut({ depth: 5 }), cut({ depth: null, through: true })], 18, 0.2)).toBeCloseTo(18.2, 9);
    expect(deepestCut([cut({ depth: 30, nothingToCut: "no" })], 18, 0.2)).toBeNull();
    expect(deepestCut([], 18, 0.2)).toBeNull();
  });
});

/** Sentences of the core (build.rs, heights.rs) that name shapes and hold other numbers, with the shapes they name. */
const NAMING: [string, number[]][] = [
  ['Going round shape 15, the tip of "90° Chamfer Ø3.175" would run 7.7 mm deep, below the floor of shape 10 beside the edge, 6 mm deep: even with no tip clearance it would.', [15, 10]],
  ['Going round shape 35, "Ø3" would cut into the wall of shape 40, 3.4 mm from its axis: choose a narrower bit.', [35, 40]],
  // The core's refusal of a chamfer's bit, as it is worded now: the two shapes, and nothing of the bit's name or its numbers.
  // The note of a tied step generated again: each "shape n" one shape, and none of the numbers after was, cut and starts.
  ["Since it was last generated: shape 10 is cut 11.5 mm deep, was 10.5; shape 11 starts 1 mm deeper.", [10, 11]],
  ["Since it was last generated: shape 12 starts 0.5 mm higher and now goes right through, was 16 mm deep; shape 4 no longer goes right through: it is cut 5 mm deep; shape 9 has nothing to cut now; and 3 more.", [12, 4, 9]],
  ["2.4 mm² of the bevel of shape 13 is left in its corners, up to 0.8 mm of material: a round bit does not reach into a corner.", [13]],
  ['Going round shape 41, "V" would come within 2.5 mm of its axis to what stands in or round shape 12, which is taken to stand to the stock\'s surface.', [41, 12]],
  ['Going round shape 15, "V" reaches 3 mm out from the edge, and another part lies within that: move the parts further apart.', [15]],
  ["Going round shape 15, the bit's tip would run 18.4 mm deep, but the stock is only 18 mm thick.", [15]],
  ['Shape 13 is a hole 6 mm wide, and "Ø8" is 8 mm: it would cut into the part round it. Choose one no wider than the hole.', [13]],
  ['The radius of "Ø6" is 3 mm, and shape 10 runs only 2 mm past the part\'s open edges: the tool leaves material on the part where those edges meet its walls.', [10]],
  ['The radius of "Ø6" is 3 mm, and the stock\'s edge or another part leaves shape 10 less than that past the part\'s open edges.', [10]],
  ["Run this after the material above its shapes is gone: 6 mm over shapes 12 and 14, 11 mm over shape 13.", [12, 14, 13]],
  ["Run this after the material above 5 mm is gone over shape 12, where it starts.", [12]],
  ["Shape 11 begins 19 mm up, above the surface of the stock, which is 18 mm thick.", [11]],
  ["Leaving 3 mm above the floor leaves nothing of shape 11 to cut: it is 3 mm from its top to its floor.", [11]],
  ["Shapes 13 and 20 are the part's, in a drawing that is scaled or mirrored, and would be scaled with it.", [13, 20]],
  ["Shape 16 is drilled to 1 mm above its point, 5.2 mm deep.", [16]],
  ["Shape 12 starts 2 mm deep, and the drill would go only 1.5 mm deep in it.", [12]],
  ['Shapes 10, 11 and 12 are drilled 6.2 mm deep, but the cutting edges of "Ø3" are only 12 mm long.', [10, 11, 12]],
  ["1 of its shapes is not in the part's new STEP file (shape 16): take it out, or choose another.", [16]],
  ['Shape 13 is a bevel of 45° off upright, 1.5 mm wide, and "V" cuts one of 30°: choose a V-bit of 90°.', [13]],
  ['No end mill of the step fits in shape 13, so it is not cut: the smallest, "Ø8", is 8 mm wide.', [13]],
  [`No end mill of the step fits in an area of shape 13, the part's outline, 5 mm deep, so it is not cut: the smallest, "Ø8", is 8 mm wide.`, [13]],
  [`The radius of "Ø6" is 3 mm, and Clear round the part is only 2 mm at shape 13, the part's outline: the tool leaves material on the part where its open edges meet its walls.`, [13]],
  ["Nothing is left of shape 10 once it is kept within the stock and the part's outline and off the other parts, so it is not cut.", [10]],
  ["Shape 16 ends in a point whose depth is not known: the drill's tip goes down to where the hole's full width ends, 6 mm deep, and no further.", [16]],
  ["The cut goes 18.2 mm deep, but the cutting edges are only 12 mm long.", []],
  ['The cut goes 15 mm deep, but "Ø2×12" reaches only 12 mm there: the material beside it stands from 0 mm.', []],
];

describe("the shapes the core's sentences name", () => {
  it.each(NAMING)("are found in: %s", (sentence, ids) => {
    expect(shapesNamed(sentence)).toEqual(ids);
  });

  it("leave out the tools' names, by name, so that a name with a shape or an inch mark in it names nothing", () => {
    const wall = (bit: string) => `Going round shape 35, "${bit}" would cut into the wall of shape 40, 3.4 mm from its axis: choose a bit no more than 6.8 mm wide.`;
    expect(shapesNamed(wall("V 60° shape 7"), ["V 60° shape 7"])).toEqual([35, 40]);
    expect(shapesNamed(wall("Shapes 1 and 2"), ["Shapes 1 and 2"])).toEqual([35, 40]);
    // An inch mark in a name: what lies between two quote marks is not taken out, so no shape is swallowed.
    expect(shapesNamed(wall('1/4" V-bit'), ['1/4" V-bit'])).toEqual([35, 40]);
    expect(shapesNamed(`"1/4" V-bit" leaves shape 3 rough, and "Ø3" shape 4 too.`, ['1/4" V-bit', "Ø3"])).toEqual([3, 4]);
    // The longer name first: one name inside another leaves nothing of it behind.
    expect(shapesNamed(wall("V shape 7 long"), ["V", "V shape 7 long"])).toEqual([35, 40]);
    // Without the names, a name's words are read as the sentence's.
    expect(shapesNamed(wall("V 60° shape 7"))).toEqual([35, 7, 40]);
    expect(sayingsByShape([wall("V 60° shape 7")], ["V 60° shape 7"]).has(7)).toBe(false);
  });

  it("give each shape the sentences that name it", () => {
    const said = sayingsByShape(["Shape 12 reaches past the edge of the stock: what of it lies outside it is not cut.", "Shapes 12 and 13 are cut right through the stock, as they go through the part."]);
    expect(said.get(12)?.length).toBe(2);
    expect(said.get(13)?.length).toBe(1);
    expect(said.has(14)).toBe(false);
  });
});

describe("the heading over a step's rows", () => {
  it("is depths from the part, and edges from it for a chamfer", () => {
    expect(cutsHeading("pocket", ["part.step"])).toBe('Depths from "part.step".');
    expect(cutsHeading("contour", ["a", "b"])).toBe('Depths from "a" and "b".');
    expect(cutsHeading("drill", [])).toBe("Depths from the part.");
    expect(cutsHeading("chamfer", ["part.step"])).toBe('Edges from "part.step".');
  });
});

describe("the row of a chamfer's plain edge", () => {
  const plain = feature({ kind: "edge", floor: 15, top: 15, edge: { side: "inside", width: 0 } });

  it("bevels it to the step's width, in a field the step's width gives back, and says how far down it lies", () => {
    const row = cutRow(cut({ start: 3, depth: null, width: 1, widthFrom: "step", widest: 15, side: "inside" }), plain, "chamfer", 18, null, 200, 1);
    expect(row).toEqual({
      shape: 13,
      text: "plain edge, 1 mm, 3 mm down",
      title: "A plain edge: the material is cut away inside it. Bevelled 1 mm wide, the step's width for plain edges: asked for, and no cut into the part.",
      width: { before: "plain edge", value: 1, typed: false, own: 1, ownIs: "Step's", rounded: false, rest: "3 mm down", most: { most: 15, by: "bottom" } },
    });
  });

  it("bevels it to a width typed for it, with the step's beside to take again", () => {
    const row = cutRow(cut({ start: 0, depth: null, width: 2.5, widthFrom: "row", side: "outside" }), { ...plain, floor: 18, top: 18 }, "chamfer", 18, null, 200, 1);
    expect(row.text).toBe("plain edge, 2.5 mm");
    expect(row.title).toBe("A plain edge: the material is cut away outside it. Bevelled 2.5 mm wide, the width typed for it: asked for, and no cut into the part.");
    expect(row.width).toEqual({ before: "plain edge", value: 2.5, typed: true, own: 1, ownIs: "Step's", rounded: false, rest: "" });
    expect(ownWords(row.width!.own, row.width!.ownIs)).toBe("Step's: 1");
    expect(ownWords(1.5)).toBe("Part's: 1.5");
  });

  it("rounded by a corner-rounding bit, says the bit's radius and has no field", () => {
    const row = cutRow(cut({ start: 3, depth: null, width: 3, widthFrom: "bit", side: "inside" }), plain, "chamfer", 18, null, 200, 1);
    expect(row).toEqual({ shape: 13, text: "plain edge, r 3, 3 mm down", title: "A plain edge: the material is cut away inside it. Rounded to the bit's radius, 3 mm: a width typed for it is not used." });
  });

  it("while its cut is not known, says it is a plain edge, its side and how far down it lies", () => {
    const drawing = { ...design, regions: [...design.regions, { id: 16, layer: 1, outer: [], holes: [], feature: plain }] };
    expect(shapeRow(16, drawing, 18)).toEqual({ shape: 16, text: "plain edge", title: "A plain edge, inside, 3 mm down." });
  });

  it("is held to the most the core says, by the stock where that is the stock's longer side", () => {
    expect(widestMost(12.5, 200)).toEqual({ most: 12.5, by: "bottom" });
    expect(widestMost(200, 200)).toEqual({ most: 200, by: "stock" });
    expect(widestMost(150.123, 150.1234)).toEqual({ most: 150.123, by: "stock" });
    expect(widestMost(5, Infinity)).toEqual({ most: 5, by: "bottom" });
  });

  it("takes the chamfer's width from its task in the table", () => {
    const step = { regionIds: [16], task: { type: "chamfer", width: 1.2 } } as unknown as Step;
    const drawing = { ...design, regions: [...design.regions, { id: 16, layer: 1, outer: [], holes: [], feature: plain }] };
    const table = cutTable(step, drawing, { cuts: [cut({ shape: 16, start: 3, depth: null, widthFrom: "step", width: 1.2 })] }, true, 18);
    expect(table.rows[0].width).toMatchObject({ value: 1.2, own: 1.2, typed: false, ownIs: "Step's" });
  });
});
