// What the core finds of a part that is no shape, and how the page keeps it
// and shows it. The fixtures found-*.json are what the core gives for parts
// the reader read (slice 3.5b), with their faces and without.

import { describe, expect, it, vi } from "vitest";
import type { Design, FoundShape, PlacedModel, Step } from "../core/types";
import { carried, featureWords, shapeLabel, shapesOf, withFeatures } from "./features";
import { NOTE_KINDS, SLOPES_TOO_SMALL, carryNotes, createFeatureNotes, holesBehind, holesOf, noteMarks, plainBehind, plainOf, slopesSaid, standingKey, withSetAside, type Found } from "./notes";
import { cutRow } from "./cuts";
import { liftedTo, movedBy, turnedTo, withModel } from "./place";
import counterbore from "./fixtures/found-counterbore.json";
import point from "./fixtures/found-point-118.json";
import through from "./fixtures/found-through-hole.json";

const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ ...(point.placed as PlacedModel), ...extra });
const shapes = (found: { shapes: unknown[] }) => found.shapes as FoundShape[];

const CLOSED = "A round hole 6 mm wide at (20, 20) lies closed inside the part: it is not reached.";
const DOWN = "A round hole 4 mm wide at (35.5, 20) opens downward, under the part: it is not reached from above.";
const SLANT = "A hole 6 mm wide at 90° to upright, near (12, 30): it is not cut from above.";
const BOTTOM = "A round hole 6 mm wide at (20, 20) opens at its bottom into what lies under it: its bottom is not given.";
const FACES = "The part's faces do not fit its triangles, so its holes are told from its triangles alone.";

describe("what the core says of a part that is no shape, where it lies", () => {
  it("is carried with the part when it is moved or turned, and left as it is when nothing moves", () => {
    expect(carryNotes([CLOSED], part(), movedBy(part(), 5, -2))).toEqual(["A round hole 6 mm wide at (25, 18) lies closed inside the part: it is not reached."]);
    // A quarter turn about the middle of the box, 60 by 40 at (10, 10): the middle is (40, 30); (20, 20) goes to (50, 10).
    expect(carryNotes([CLOSED, SLANT], part(), turnedTo(part(), 90))).toEqual([
      "A round hole 6 mm wide at (50, 10) lies closed inside the part: it is not reached.",
      "A hole 6 mm wide at 90° to upright, near (40, 2): it is not cut from above.",
    ]);
    expect(carryNotes([FACES], part(), movedBy(part(), 5, 0))).toEqual([FACES]);
    expect(carryNotes([CLOSED], part(), liftedTo(part(), 3))).toEqual([CLOSED]);
  });

  it("is not carried to another side up, where it would be another part's", () => {
    expect(carryNotes([CLOSED], part(), { ...part(), up: "-z" })).toEqual([CLOSED]);
  });
});

describe("every place the core's sentences name", () => {
  it("is carried with the part: a sentence whose wording leaves a place behind fails here", () => {
    const moved = movedBy(part(), 7, -3);
    const placesOf = (text: string) => [...text.matchAll(/\((-?[\d.]+), (-?[\d.]+)\)/g)].map((m) => [Number(m[1]), Number(m[2])]);
    for (const sentence of [...SAID.map(([s]) => s), ...FIXTURES]) {
      const places = placesOf(sentence);
      const now = placesOf(carryNotes([sentence], part(), moved)[0]);
      expect(now.length, sentence).toBe(places.length);
      now.forEach(([x, y], i) => expect([x, y], sentence).toEqual([places[i][0] + 7, places[i][1] - 3]));
    }
  });
});

describe("a part whose faces were set aside when it was read or kept", () => {
  it("has that said among its notes, once, the core having been given none to say it of", () => {
    const found = { shapes: [], notes: [CLOSED] };
    expect(withSetAside(found, { facesSetAside: true }).notes).toEqual([FACES, CLOSED]);
    expect(withSetAside({ shapes: [], notes: [FACES] }, { facesSetAside: true }).notes).toEqual([FACES]);
    expect(withSetAside(found, {})).toBe(found);
  });
});

describe("the notes of the parts, kept for the visit", () => {
  const found = (notes: string[]): Found => ({ shapes: shapes(point.withFaces), notes });

  it("are kept by file, body and side up, and carried to where a part of them lies", () => {
    const notes = createFeatureNotes(async () => found([]));
    notes.put(part(), found([CLOSED]));
    expect(notes.get(movedBy(part(), 5, -2))).toEqual({ notes: ["A round hole 6 mm wide at (25, 18) lies closed inside the part: it is not reached."], holes: ["hole@30.00,20.00,5.00/d4.00:point"], plain: [] });
    expect(notes.get({ ...part(), up: "-z" })).toBeUndefined();
    expect(notes.get({ ...part(), body: 1 })).toBeUndefined();
    expect(standingKey(part())).not.toBe(standingKey({ ...part(), fingerprint: "b".repeat(64) }));
  });

  it("carry a sentence said of a part beside what the core found, once, until its file is looked for again", () => {
    const notes = createFeatureNotes(async () => found([]));
    const heard = vi.fn();
    notes.hear(heard);
    notes.put(part(), found([CLOSED]));
    notes.say(part(), "Said.");
    notes.say(part(), "Said.");
    expect(notes.get(movedBy(part(), 5, -2))?.notes).toEqual(["A round hole 6 mm wide at (25, 18) lies closed inside the part: it is not reached.", "Said."]);
    notes.lookAgain(part().fingerprint);
    expect(notes.get(part())?.notes).toHaveLength(1);
  });

  it("keep the area not reached from above beside the sentences, where the core gave it", () => {
    const notes = createFeatureNotes(async () => found([]));
    notes.put(part(), { ...found([]), unreached: 790 });
    expect(notes.get(movedBy(part(), 5, -2))?.unreached).toBe(790);
    notes.put(part(), { ...found([]), unreached: 0 });
    expect(notes.get(part())?.unreached).toBe(0);
    notes.put(part(), found([]));
    expect(notes.get(part())).not.toHaveProperty("unreached");
  });

  it("are asked of the core once for a part whose shapes were not worked out in this visit, and the card hears of them", async () => {
    const ask = vi.fn(async () => found([DOWN]));
    const notes = createFeatureNotes(ask);
    const heard = vi.fn();
    notes.hear(heard);
    await Promise.all([notes.ask(part()), notes.ask(movedBy(part(), 1, 1))]);
    expect(ask).toHaveBeenCalledTimes(1);
    expect(notes.ask(part())).toBeNull();
    expect(notes.get(part())?.notes).toEqual([DOWN]);
    expect(heard).toHaveBeenCalled();
  });

  it("are not asked again when they could not be had, until the model's file is looked for again", async () => {
    const ask = vi.fn(async (): Promise<Found> => {
      throw new Error("This model is not kept in this browser.");
    });
    const notes = createFeatureNotes(ask);
    await notes.ask(part());
    expect(notes.get(part())).toBeUndefined();
    expect(notes.ask(part())).toBeNull();
    notes.lookAgain(part().fingerprint);
    await notes.ask(part());
    expect(ask).toHaveBeenCalledTimes(2);
  });
});

/**
 * Every sentence the core says of a part that is no shape, as far as it is known here (crates/inlay-core/src/holes.rs and the
 * wasm's lib.rs, slice 3.5b), with the kind of mark it goes under. The fixtures' own notes are added to them.
 */
const SAID: [string, string][] = [
  [CLOSED, "not reached"],
  [DOWN, "not reached"],
  [SLANT, "not reached"],
  [BOTTOM, "bottom unknown"],
  ["A round hole 6 mm wide at (20, 20) narrows to the part's bottom and opens there: its bottom is not given.", "bottom unknown"],
  ["A round hole 6 mm wide at (20, 20) is covered above in part: it is not reached from above.", "not reached"],
  [FACES, "faces set aside"],
  ["Some of the part's faces do not fit what their triangles show: they are set aside, and what they would tell of its holes is told from its triangles alone.", "faces set aside"],
  ["The part's faces could not be read: the part's faces are not as a reader writes them (expected value at line 1). Its holes are told from its triangles alone.", "faces set aside"],
  ["The part's faces say the round wall 6 mm wide at (20, 20) is a hole's, its triangles that it is a pin's: the triangles are believed.", "faces doubted"],
  ["The part's faces say the round wall 6 mm wide at (20, 20) is a pin's, its triangles that it is a hole's: the triangles are believed.", "faces doubted"],
  // crates/inlay-core/src/edges.rs, slice 3.6.
  ["A bevel or rounding along part of an edge only: 2, not cut by a chamfer.", "edge in part"],
  ["Not reached from above: 790 mm² of faces that look down or lie under what is higher.", "unreached"],
  ["Not reached from above: under 1 mm² of faces that look down or lie under what is higher.", "unreached"],
  ["Sloped or curved: 12 faces, cut to the part later.", "sloped"],
  // slice 5.8: the faces as slopes, shapes of kind surface.
  ["Sloped or curved: 12 faces, as 3 shapes a pocket down to the part can be held to.", "sloped"],
  ["Sloped or curved: 2 faces, too small to be shapes.", "sloped"],
  ["Sloped or curved: 5 faces, seen from above only in pieces too small to be shapes.", "sloped"],
  ["Sloped or curved: 5 faces, none of them seen from above.", "sloped"],
  ["Sloped or curved: 1 face, not seen from above.", "sloped"],
];
const FIXTURES = [point, counterbore, through].flatMap((fixture) => [...fixture.withFaces.notes, ...fixture.withoutFaces.notes]) as string[];

describe("the notes on a part's card", () => {
  it.each(SAID)("files %s under its kind", (sentence, kind) => {
    expect(NOTE_KINDS.find((one) => one.says.test(sentence))?.kind).toBe(kind);
  });

  it("are a few words by what they say, with the sentences behind them", () => {
    expect(noteMarks([CLOSED, DOWN, SLANT, BOTTOM, FACES])).toEqual([
      { text: "3 holes not reached", title: [CLOSED, DOWN, SLANT].join("\n"), help: "hole-not-reached" },
      { text: "1 hole's bottom unknown", title: BOTTOM, help: "hole-bottom-unknown" },
      { text: "Faces set aside", title: FACES, help: "faces-set-aside" },
    ]);
    expect(noteMarks(SAID.filter(([, kind]) => kind === "faces doubted").map(([sentence]) => sentence)).map((m) => m.text)).toEqual(["Faces doubted at 2 walls"]);
    expect(noteMarks([SAID[7][0]]).map((m) => m.text)).toEqual(["Faces set aside"]);
    expect(noteMarks(["Something else the core found."])).toEqual([{ text: "1 note", title: "Something else the core found.", help: "core-notes" }]);
    expect(noteMarks([])).toEqual([]);
  });
});

describe("a part's holes as the core now tells them apart", () => {
  const steps = (...used: number[][]) => used.map((regionIds) => ({ regionIds })) as Step[];
  const design = (): Design => ({ sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [], models: [part({ size: through.placed.size as [number, number, number] })] });

  it("keeps a step's hole right through when shapes written from the triangles alone are written anew with the faces", () => {
    const before = withFeatures(design(), 1, shapes(through.withoutFaces), []);
    const hole = shapesOf(before, 1).find((r) => r.feature?.hole?.end === "through")!;
    const after = withFeatures(before, 1, shapes(through.withFaces), steps([hole.id]));
    expect(shapesOf(after, 1).find((r) => r.id === hole.id)?.feature).toMatchObject({ key: hole.feature!.key, hole: { end: "through", diameter: 6 } });
    expect(shapesOf(after, 1).some((r) => r.feature?.lost)).toBe(false);
  });

  it("says when the drawing's shapes were written before: a flat hole without its end, a pointed hole missing", () => {
    for (const fixture of [counterbore, point]) {
      const old = withFeatures(design(), 1, shapes(fixture.withoutFaces), []);
      const noted = { notes: [], holes: holesOf(shapes(fixture.withFaces)) };
      expect(holesBehind(noted, old, 1)).toBe(true);
      expect(holesBehind(noted, withFeatures(old, 1, shapes(fixture.withFaces), []), 1)).toBe(false);
    }
    // A part whose only hole goes through had it told apart before too.
    const old = withFeatures(design(), 1, shapes(through.withoutFaces), []);
    expect(holesBehind({ notes: [], holes: holesOf(shapes(through.withFaces)) }, old, 1)).toBe(false);
  });
});

describe("a hole ending in a point, as the core gives it", () => {
  const hole = shapes(point.withFaces).find((s) => s.feature.kind === "hole")!;

  it("is named by its width, its point and how deep its tip lies", () => {
    expect(hole.feature.hole).toMatchObject({ diameter: 4, end: "point" });
    expect(featureWords(hole.feature, "point-118.step", 10)).toBe("on point-118.step, Ø 4, point 118°, tip 6.2 mm deep");
    expect(shapeLabel({ id: 3, open: false, feature: hole.feature, partName: "point-118.step", locked: false, selected: false, thickness: 10 })).toBe("Shape 3, on point-118.step, Ø 4, point 118°, tip 6.2 mm deep");
  });

  it("is a drilling's row that says the number is its tip's, with where its full width ends", () => {
    const depth = 10 - hole.feature.hole!.tip!;
    expect(cutRow({ shape: 3, start: 0, depth, through: false, side: "inside" }, hole.feature, "drill", 10)).toEqual({
      shape: 3,
      text: "Ø 4, point 118°, tip 6.2 mm",
      title: "From 0 mm down to the point, 6.2 mm deep. Full width to 5 mm.",
    });
  });

  it("has its tip lifted with the part, as its floor and top are", () => {
    const written = withFeatures({ sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [], models: [part()] }, 1, shapes(point.withFaces), []);
    const lifted = withModel(written, 1, (m) => liftedTo(m, 2));
    const was = shapesOf(written, 1).find((r) => r.feature?.kind === "hole")!.feature!;
    const now = shapesOf(lifted, 1).find((r) => r.feature?.kind === "hole")!.feature!;
    expect(now.floor).toBeCloseTo(was.floor + 2, 12);
    expect(now.top).toBeCloseTo(was.top! + 2, 12);
    expect(now.hole!.tip).toBeCloseTo(was.hole!.tip! + 2, 12);
    expect(carried(written, part(), part())).toBe(written);
  });
});

describe("the notes of level edges and of what cannot be seen from above (slice 3.6)", () => {
  // As the core words them (crates/inlay-core/src/edges.rs), and as the plan did.
  const PART = "A bevel or rounding along part of an edge only: 1, not cut by a chamfer.";
  const UNREACHED = "Not reached from above: 790 mm² of faces that look down or lie under what is higher.";
  const SLOPED = "Sloped or curved: 12 faces, cut to the part later.";

  it("are marks in a few words, with what they count", () => {
    expect(noteMarks([PART])).toEqual([{ text: "1 uneven bevel along an edge: not cut", title: "A chamfer cuts a bevel or rounding along part of an edge where it is one even strip. This one is not, so it is not cut.", help: "uneven-bevel" }]);
    // The core's sentence now: the same mark, counted.
    expect(noteMarks(["A bevel or rounding along part of an edge that is not one even strip: 3, not cut by a chamfer."]).map((m) => m.text)).toEqual(["3 uneven bevels along an edge: not cut"]);
    expect(noteMarks([PART.replace(": 1,", ": 2,")]).map((m) => m.text)).toEqual(["2 uneven bevels along an edge: not cut"]);
    expect(noteMarks(["A bevel along part of an edge: not cut by a chamfer."]).map((m) => m.text)).toEqual(["1 uneven bevel along an edge: not cut"]);
    expect(noteMarks(["Not reached from above: under 1 mm² of faces that look down or lie under what is higher."]).map((m) => m.text)).toEqual(["under 1 mm² not reached"]);
    expect(noteMarks(["Sloped or curved: 1 face, cut to the part later."]).map((m) => m.text)).toEqual(["Sloped faces: 1"]);
    expect(noteMarks([UNREACHED, "Not reached from above: 10.4 mm² under the shelf."]).map((m) => m.text)).toEqual(["800 mm² not reached"]);
    // A sentence of a core before slopes were shapes: the faces counted, and no count of slopes.
    expect(noteMarks([SLOPED]).map((m) => m.text)).toEqual(["Sloped faces: 12"]);
    expect(noteMarks(["Sloped or curved faces, cut to the part later."]).map((m) => m.text)).toEqual(["Sloped faces"]);
    expect(noteMarks([SLOPED])[0].slopes).toBeUndefined();
  });

  it("say the slopes the core made of the sloped faces, its sentence on hover, or that none was large enough", () => {
    const AS = "Sloped or curved: 12 faces, as 3 shapes a pocket down to the part can be held to.";
    expect(noteMarks([AS])).toEqual([{ text: "Slopes: 3", title: AS, slopes: 3, help: "slopes" }]);
    const ONE = "Sloped or curved: 1 face, as 1 shape a pocket down to the part can be held to.";
    expect(noteMarks([ONE])).toEqual([{ text: "Slopes: 1", title: ONE, slopes: 1, help: "slopes" }]);
    const SMALL = "Sloped or curved: 2 faces, too small to be shapes.";
    expect(noteMarks([SMALL])).toEqual([{ text: SLOPES_TOO_SMALL, title: SMALL, slopes: 0, help: "slopes" }]);
    expect(SLOPES_TOO_SMALL).toBe("Sloped faces: none large enough to be a shape");
    const PIECES = "Sloped or curved: 5 faces, seen from above only in pieces too small to be shapes.";
    expect(noteMarks([PIECES]).map((m) => m.text)).toEqual([SLOPES_TOO_SMALL]);
    for (const hidden of ["Sloped or curved: 5 faces, none of them seen from above.", "Sloped or curved: 1 face, not seen from above."])
      expect(noteMarks([hidden]).map((m) => m.text)).toEqual(["Sloped faces: none seen from above"]);
    // Of two bodies' sentences, the slopes added up.
    expect(slopesSaid([AS, ONE, SMALL])).toBe(4);
    expect(slopesSaid([SMALL])).toBe(0);
    expect(slopesSaid([SLOPED])).toBeUndefined();
  });

  it("are not taken for the notes of holes, nor these for them", () => {
    expect(noteMarks([UNREACHED, CLOSED]).map((m) => m.text)).toEqual(["790 mm² not reached", "1 hole not reached"]);
  });
});

describe("a level edge of a part, as the drawing names it", () => {
  const edge = (extra: Partial<NonNullable<FoundShape["feature"]["edge"]>>, floor = 8): FoundShape["feature"] => ({ model: 1, key: "edge@1", kind: "edge", floor, top: 10, edge: { side: "outside", width: 2, ...extra } });

  it("says a bevel's width and the V-bit that cuts it, twice its angle off upright, or a rounding's radius, its side and how deep its foot lies", () => {
    expect(featureWords(edge({ angle: 45 }), "plate.step", 12)).toBe("on plate.step, bevel 2 mm, V-bit 90°, outside, foot 4 mm deep");
    expect(featureWords(edge({ side: "inside", width: 1.5, angle: 30 }), "plate.step", 12)).toBe("on plate.step, bevel 1.5 mm, V-bit 60°, inside, foot 4 mm deep");
    expect(featureWords(edge({ width: 3, radius: 3 }, 7), "plate.step", 12)).toBe("on plate.step, rounded r 3, outside, foot 5 mm deep");
  });

  it("is a chamfer's row in the same words", () => {
    expect(cutRow({ shape: 4, start: 2, depth: 4, through: false, side: "outside", width: 2 }, edge({ angle: 45 }), "chamfer", 12).text).toBe("2 mm, V-bit 90°, 2 mm down");
    expect(cutRow({ shape: 4, start: 0, depth: 3, through: false, side: "inside", width: 3 }, edge({ side: "inside", width: 3, radius: 3 }), "chamfer", 12).text).toBe("r 3");
  });
});

describe("a part's plain edges as the core now finds them", () => {
  const design = (): Design => ({ sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [], models: [part({ size: through.placed.size as [number, number, number] })] });
  const old = shapes(through.withFaces);
  const rim: FoundShape = { outer: old[2].outer, holes: [], feature: { model: 1, key: "plain@outside@10.00", kind: "edge", floor: 10, top: 10, edge: { side: "outside", width: 0 } } };
  const bevel: FoundShape = { outer: old[2].outer, holes: [], feature: { model: 1, key: "edge@b", kind: "edge", floor: 9, top: 10, edge: { side: "outside", width: 1, angle: 45 } } };

  it("are the keys of the plain edges alone", () => {
    expect(plainOf([...old, rim, bevel])).toEqual(["plain@outside@10.00"]);
    expect(plainOf(old)).toEqual([]);
  });

  it("are said to be missing where the core finds some and the drawing's shapes of the part have none", () => {
    const noted = { notes: [], holes: [], plain: plainOf([...old, rim]) };
    const written = withFeatures(design(), 1, old, []);
    expect(plainBehind(noted, written, 1)).toBe(true);
    expect(plainBehind(noted, withFeatures(written, 1, [...old, rim], []), 1)).toBe(false);
    // A part with none, or notes from before plain edges were found, says nothing.
    expect(plainBehind({ notes: [], holes: [], plain: [] }, written, 1)).toBe(false);
    expect(plainBehind({ notes: [], holes: [] }, written, 1)).toBe(false);
  });
});
