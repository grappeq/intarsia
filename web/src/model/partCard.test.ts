import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Found, Overlap, PartChecked, PlacedModel, Project, ShapeJudged, StockTimeline } from "../core/types";
import { initial as start, reducer, type Action, type AppState } from "../state/store";
import { cardOf, depth, goActions, quoted, type Card, type CardLine } from "./partCard";

const found = (most: number, change: Partial<Found> = {}): Found => ({ most, at: [10, 20], area: 12, cells: 40, ...change });
const model = { id: 1, name: "Block" } as unknown as PlacedModel;
const other = { id: 2, name: "Bracket" } as unknown as PlacedModel;

function part(change: Partial<PartChecked> = {}): PartChecked {
  return { model: 1, name: "Block", unchecked: null, why: null, cells: 100, end: { left: null, leftSloped: null, cutInto: null }, tied: null, drawn: null, ...change };
}

const project = { id: "p", name: "P", design: { models: [model, other], regions: [], layers: [] }, steps: [{ id: "a", name: "Pocket" }, { id: "b", name: "Engrave" }, { id: "c", name: "Facing" }] } as unknown as Project;
const result = (models: PartChecked[] | undefined, more: Partial<StockTimeline> = {}) =>
  ({ steps: [{ stepId: "a" }, { stepId: "b" }, { stepId: "c" }], models, smallest: 0.05, snapshots: [{}, { against: new Float32Array(4) }, {}, {}], ...more }) as unknown as StockTimeline;
const worked = (r: StockTimeline, p: Project = project) => ({ project: p, result: r });

function lines(card: Card): CardLine[] {
  if (card.state !== "checked") throw new Error(`not checked: ${card.state}`);
  return card.lines;
}
const texts = (card: Card) => lines(card).map((l) => l.text);

const shape = (id: number, kind: ShapeJudged["kind"], verdict: ShapeJudged["verdict"], wall: ShapeJudged["wall"] = null): ShapeJudged => ({ shape: id, kind, verdict, cells: 10, share: 0.5, shareInside: null, most: null, wall });
const wall = (places: number) => ({ places, held: 10, length: 40 });

describe("the card before and after the stock is worked out", () => {
  it("says it is not worked out, with the button that does it", () => {
    expect(cardOf(null, project, model)).toEqual({ state: "notWorked", text: "The stock is not worked out yet", action: "Work it out" });
    expect(cardOf({ project, result: null }, project, model)).toMatchObject({ state: "notWorked" });
    expect(cardOf({ project, result: null, errors: [] }, project, model)).toMatchObject({ state: "notWorked" });
  });

  it("says it was called off, as the stage does", () => {
    expect(cardOf(null, project, model, true)).toEqual({ state: "calledOff", text: "Cancelled: the stock is not worked out", action: "Work it out" });
  });

  it("says it could not be worked out, with the first error on hover and a button to try again", () => {
    const failed = cardOf({ project, result: null, errors: ["The tool is too short.", "Another."] }, project, model);
    expect(failed).toEqual({ state: "failed", text: "The stock could not be worked out", title: "The tool is too short.", action: "Try again" });
    // A failure is a failure whichever project it was for, and a call-off does not hide it.
    expect(cardOf({ project: { ...project }, result: null, errors: ["No."] }, project, model, true)).toMatchObject({ state: "failed" });
  });

  it("says the numbers are out of date for another project than the one now, and gives none", () => {
    const changed = { ...project };
    const card = cardOf(worked(result([part({ end: { left: found(5), leftSloped: null, cutInto: null } })])), changed, model);
    expect(card).toEqual({ state: "stale", text: "The project has changed since the stock was worked out", action: "Work it out again" });
  });

  it("says nothing for a project with no list, and for a part the list does not know", () => {
    const empty = { ...project, steps: [] };
    expect(cardOf(worked(result([part()]), empty), empty, model)).toEqual({ state: "nothing" });
    expect(cardOf(worked(result([part({ model: 9 })])), project, model)).toEqual({ state: "nothing" });
    expect(cardOf(worked(result(undefined)), project, model)).toEqual({ state: "nothing" });
  });

  it("is made of what an older core gives: no places, shapes, overlaps or why", () => {
    const old = result([part({ end: { left: found(5), leftSloped: null, cutInto: null } })]);
    expect(texts(cardOf(worked(old), project, model))).toEqual(["Wood left: up to 5.0 mm"]);
    const bare = result([{ model: 1, name: "Block", unchecked: null, cells: 1, tied: null, drawn: null } as unknown as PartChecked]);
    expect(texts(cardOf(worked(bare), project, model))).toEqual(["The stock is as the model has it"]);
  });
});

describe("a part that is not checked", () => {
  const say = (why: PartChecked["why"]) => cardOf(worked(result([part({ unchecked: "The part's sentence.", why })])), project, model);

  it("says why in a few words, and the core's sentence on hover", () => {
    expect(say("notHere")).toEqual({ state: "unchecked", text: "Not checked: file not here", title: "The part's sentence." });
    expect(say({ noMap: "a corner is not a number" })).toMatchObject({ text: "Not checked: no map" });
    expect(say("noRoom")).toMatchObject({ text: "Not checked: no room" });
    expect(say("tooHigh")).toMatchObject({ text: "Not checked: higher than the stock" });
  });

  it("says only that, for a core that does not say why", () => {
    expect(say(undefined)).toMatchObject({ text: "Not checked", title: "The part's sentence." });
    expect(say(null)).toMatchObject({ text: "Not checked" });
  });

  it("goes by a sentence being there: a part with none is checked, also where the field is missing", () => {
    const missing = { model: 1, name: "Block", cells: 1, end: { left: null, leftSloped: null, cutInto: null }, tied: null, drawn: null } as unknown as PartChecked;
    expect(cardOf(worked(result([missing])), project, model).state).toBe("checked");
  });
});

describe("a part that is checked", () => {
  const card = (change: Partial<PartChecked>, more: Partial<StockTimeline> = {}) => cardOf(worked(result([part(change)], more)), project, model);

  it("has one quiet line where nothing differs", () => {
    const only = lines(card({}));
    expect(only).toHaveLength(1);
    expect(only[0]).toMatchObject({ text: "The stock is as the model has it", tone: "quiet", title: "Nothing differs by 0.05 mm or more." });
    expect(only[0].go).toBeUndefined();
  });

  it("says wood left, the most and the places, with one place said in the singular", () => {
    const left = (count: number) => card({ end: { left: found(5), leftSloped: null, cutInto: null }, places: { largest: [], count, area: 20 } });
    expect(texts(left(3))).toEqual(["Wood left: up to 5.0 mm in 3 places, 20.0 mm² in all"]);
    expect(texts(left(1))).toEqual(["Wood left: up to 5.0 mm in 1 place, 20.0 mm² in all"]);
    expect(texts(left(14))).toEqual(["Wood left: up to 5.0 mm in 14 places, 20.0 mm² in all"]);
    expect(texts(card({ end: { left: found(0.3), leftSloped: null, cutInto: null }, places: { largest: [], count: 5, area: 1 } }))).toEqual(["Wood left: up to 0.3 mm in 5 places, 1.0 mm² in all"]);
    expect(lines(left(3))[0]).toMatchObject({ tone: "plain", go: { to: "stock", at: 3, colours: true } });
    expect(lines(left(3))[0].title).toContain("X 10.0 Y 20.0");
  });

  it("says how little the wood left is: the area of all the places, in the card's way, and under a tenth as that", () => {
    const left = (most: number, count: number, area: number) => texts(card({ end: { left: found(most), leftSloped: null, cutInto: null }, places: { largest: [], count, area } }))[0];
    // A coin box's slots, cut as the model has them: tall corners, small in all.
    expect(left(19.8, 20, 8.14)).toBe("Wood left: up to 19.8 mm in 20 places, 8.1 mm² in all");
    expect(left(0.4, 1, 0.4)).toBe("Wood left: up to 0.4 mm in 1 place, 0.4 mm² in all");
    expect(left(1, 3, 0.04)).toBe("Wood left: up to 1.0 mm in 3 places, under 0.1 mm² in all");
    expect(left(1, 3, 250.4)).toBe("Wood left: up to 1.0 mm in 3 places, 250 mm² in all");
    // An older core gives no places, and no count to say: as it was. A place count with no area says no area.
    expect(texts(card({ end: { left: found(5), leftSloped: null, cutInto: null } }))).toEqual(["Wood left: up to 5.0 mm"]);
    expect(texts(card({ end: { left: found(5), leftSloped: null, cutInto: null }, places: { largest: [], count: 4 } as never }))).toEqual(["Wood left: up to 5.0 mm in 4 places"]);
  });

  it("says wood on sloped or curved faces short, and that it is cut to the model later on hover", () => {
    const c = card({ end: { left: null, leftSloped: found(2), cutInto: null } });
    expect(texts(c)).toEqual(["On sloped or curved faces: up to 2.0 mm"]);
    expect(lines(c)[0].title).toContain("cut to the model later");
    expect(lines(c)[0].go).toEqual({ to: "stock", at: 3, colours: true });
  });

  it("says a cut by a step tied to the model as a check, in the past tense, leading to the stock after that step", () => {
    const c = card({ tied: { ...found(0.2), stepId: "b" } });
    expect(lines(c)).toHaveLength(1);
    expect(lines(c)[0]).toMatchObject({ text: 'Cut into by "Engrave": up to 0.2 mm', tone: "check", go: { to: "stock", at: 2, colours: true } });
    expect(lines(c)[0].title).toContain('"Engrave", a step tied to the model, took 0.2 mm out of the part');
    expect(lines(c)[0].title).toContain("The picture after that step shows it.");
    expect(lines(c)[0].title).toContain("The file is still given.");
    expect(lines(c)[0].title).not.toMatch(/\bis cut\b/);
  });

  it("says a cut by a drawn step the same way, plainly a drawn step's, and not as a check", () => {
    const c = card({ drawn: { ...found(1), stepId: "a" } });
    expect(lines(c)[0]).toMatchObject({ text: 'Cut into by "Pocket", a drawn step: up to 1.0 mm', tone: "plain", go: { to: "stock", at: 1, colours: true } });
    expect(lines(c)[0].title).toContain("took 1.0 mm out of the part");
    expect(lines(c).some((l) => l.tone === "check")).toBe(false);
  });

  it("says both where a tied and a drawn step cut, the tied one first", () => {
    const c = card({ tied: { ...found(0.5), stepId: "c" }, drawn: { ...found(2), stepId: "a" } });
    expect(lines(c).map((l) => [l.key, l.tone])).toEqual([["tied", "check"], ["drawn", "plain"]]);
  });

  describe("a cut that no step named accounts for", () => {
    const standing = (most: number) => ({ left: null, leftSloped: null, cutInto: found(most) });

    it("is said where neither a tied nor a drawn step is named", () => {
      expect(lines(card({ end: standing(0.3) }))[0]).toMatchObject({ key: "cut", text: "Cut into, by no step known: up to 0.3 mm", tone: "check", go: { to: "stock", at: 3 } });
    });

    it("is said also where it is deeper than both worsts by the smallest said or more", () => {
      const keys = (most: number, smallest?: number) => lines(card({ end: standing(most), tied: { ...found(0.2), stepId: "a" }, drawn: { ...found(0.4), stepId: "b" } }, smallest ? { smallest } : {})).map((l) => l.key);
      expect(keys(0.46)).toEqual(["tied", "drawn", "cut"]);
      expect(keys(0.45)).toEqual(["tied", "drawn", "cut"]);
      // As deep as the worst, or deeper by less than the smallest: the steps account for it.
      expect(keys(0.4)).toEqual(["tied", "drawn"]);
      expect(keys(0.44)).toEqual(["tied", "drawn"]);
      expect(keys(0.6, 0.3)).toEqual(["tied", "drawn"]);
      expect(keys(0.7, 0.3)).toEqual(["tied", "drawn", "cut"]);
    });

    it("is said against the one worst where only one step is named", () => {
      expect(lines(card({ end: standing(0.9), drawn: { ...found(0.4), stepId: "b" } })).map((l) => l.key)).toEqual(["drawn", "cut"]);
      expect(lines(card({ end: standing(0.41), drawn: { ...found(0.4), stepId: "b" } })).map((l) => l.key)).toEqual(["drawn"]);
    });
  });

  describe("a step that is not in the list", () => {
    it("is named as a step tied to the model or a drawn step, and leads to the end only where something stands there", () => {
      const gone = card({ tied: { ...found(0.2), stepId: "gone" }, drawn: { ...found(0.4), stepId: "gone" } });
      expect(lines(gone)[0].text).toBe("Cut into by a step tied to the model: up to 0.2 mm");
      expect(lines(gone)[1].text).toBe("Cut into by a drawn step: up to 0.4 mm");
      expect(lines(gone)[0].go).toBeUndefined();
      expect(lines(gone)[1].go).toBeUndefined();
      const standing = card({ tied: { ...found(0.2), stepId: "gone" }, end: { left: null, leftSloped: null, cutInto: found(0.2) } });
      expect(lines(standing)[0].go).toEqual({ to: "stock", at: 3, colours: true });
    });
  });

  it("puts the colours on only where the timeline has them", () => {
    const none = result([part({ end: { left: found(5), leftSloped: null, cutInto: null } })], { snapshots: [{}, {}, {}, {}] } as never);
    expect(lines(cardOf(worked(none), project, model))[0].go).toEqual({ to: "stock", at: 3, colours: false });
  });

  it("gives no line for a difference that has no number, and no place where none is given", () => {
    const bad = (most: number) => ({ left: found(most), leftSloped: found(most), cutInto: found(most) });
    expect(texts(card({ end: bad(NaN) }))).toEqual(["The stock is as the model has it"]);
    expect(texts(card({ end: bad(Infinity), tied: { ...found(NaN), stepId: "a" }, drawn: { ...found(undefined as never), stepId: "a" } }))).toEqual(["The stock is as the model has it"]);
    const noPlace = card({ end: { left: found(2, { at: undefined as never, area: undefined as never }), leftSloped: found(1, { at: [NaN, 1] }), cutInto: null } });
    expect(texts(noPlace)).toEqual(["Wood left: up to 2.0 mm", "On sloped or curved faces: up to 1.0 mm"]);
    expect(lines(noPlace)[0].title).not.toContain("NaN");
  });

  it("says the numbers to one decimal, and to two under a tenth", () => {
    expect(depth(5)).toBe("5.0");
    expect(depth(0.34)).toBe("0.3");
    expect(depth(0.1)).toBe("0.1");
    expect(depth(0.0996)).toBe("0.10");
    expect(depth(0.05)).toBe("0.05");
    expect(depth(0.012)).toBe("0.01");
    expect(texts(card({ end: { left: found(0.07), leftSloped: null, cutInto: null } }))).toEqual(["Wood left: up to 0.07 mm"]);
  });

  it("says the lines in order: cuts, wood left, slopes, the outline, the other shapes, overlaps", () => {
    const c = card(
      {
        tied: { ...found(0.2), stepId: "b" },
        drawn: { ...found(1), stepId: "a" },
        end: { left: found(5), leftSloped: found(2), cutInto: null },
        places: { largest: [], count: 2, area: 10 },
        shapes: [shape(7, "area", "notCut"), shape(8, "outline", "notCut", wall(0))],
      },
      { overlaps: [{ models: [1, 2], area: 30, at: [1, 2], cells: 5 } as Overlap] },
    );
    expect(lines(c).map((l) => l.key)).toEqual(["tied", "drawn", "left", "sloped", "outline", "shapes", "overlap"]);
  });

  it("is never more than eight lines: the worst case, with every kind of line and many parts overlapping", () => {
    const shapes = [shape(1, "outline", "notCut", wall(0)), shape(2, "outline", "inPart", wall(3)), ...Array.from({ length: 9 }, (_, i) => shape(10 + i, i % 2 ? "hole" : "area", i % 3 ? "notCut" : "inPart", i % 4 === 0 ? wall(0) : null))];
    const overlaps = Array.from({ length: 6 }, (_, i) => ({ models: [1, 20 + i], area: 5 + i, at: [1, 2], cells: 3 }) as Overlap);
    const c = card(
      { tied: { ...found(0.2), stepId: "a" }, drawn: { ...found(0.4), stepId: "b" }, end: { left: found(5), leftSloped: found(2), cutInto: found(3) }, places: { largest: [], count: 40, area: 99 }, shapes },
      { overlaps },
    );
    expect(lines(c).map((l) => l.key)).toEqual(["tied", "drawn", "cut", "left", "sloped", "outline", "shapes", "overlap"]);
    expect(lines(c)).toHaveLength(8);
  });
});

describe("the names in a line", () => {
  const named = (name: string) => {
    const p = { ...project, steps: [{ id: "a", name }, ...project.steps.slice(1)] } as Project;
    return lines(cardOf(worked(result([part({ tied: { ...found(0.2), stepId: "a" } })]), p), p, model))[0];
  };

  it("is cut with an ellipsis where it is long, and whole on hover", () => {
    const long = "A pocket for the very long name of a bracket";
    const line = named(long);
    expect(line.text).toBe('Cut into by "A pocket for the very l…": up to 0.2 mm');
    expect(line.title).toContain(`"${long}"`);
    expect(named("Short").text).toBe('Cut into by "Short": up to 0.2 mm');
  });

  it("does not double the quoting of a name that has quotes in it", () => {
    expect(named('Bracket "B"').text).toBe(`Cut into by "Bracket 'B'": up to 0.2 mm`);
    expect(quoted('a "b" c')).toBe(`"a 'b' c"`);
    expect(quoted("x".repeat(30))).toBe(`"${"x".repeat(23)}…"`);
    expect(quoted("x".repeat(30), false)).toBe(`"${"x".repeat(30)}"`);
    expect(quoted("x".repeat(24))).toBe(`"${"x".repeat(24)}"`);
  });
});

describe("the shapes of a part", () => {
  const card = (shapes: ShapeJudged[] | undefined, p: Project = project) => cardOf(worked(result([part({ shapes })]), p), p, model);

  it("says nothing of the shapes of an older core, or of shapes all cut or with no cells", () => {
    expect(texts(card(undefined))).toEqual(["The stock is as the model has it"]);
    expect(texts(card([shape(1, "area", "cut"), shape(2, "hole", "cut"), shape(3, "area", "noCells")]))).toEqual(["The stock is as the model has it"]);
  });

  it("says the shapes not cut and partly cut in one line, and lights them all up in the drawing by their ids", () => {
    const c = card([shape(1, "area", "notCut"), shape(2, "edge", "notCut"), shape(3, "hole", "inPart"), shape(4, "area", "cut")]);
    expect(texts(c)).toEqual(["2 shapes not cut, 1 partly cut"]);
    expect(lines(c)[0].go).toEqual({ to: "shapes", ids: [1, 2, 3] });
    expect(lines(c)[0].title).toBe("Not cut: 1 area, 1 edge. Wood is left on three quarters of a shape or more, or beside a way through nowhere is it cut down. Partly cut: 1 hole.");
  });

  it("says each alone, and the singular", () => {
    expect(texts(card([shape(1, "area", "notCut")]))).toEqual(["1 shape not cut"]);
    expect(texts(card([shape(1, "area", "inPart"), shape(2, "area", "inPart")]))).toEqual(["2 shapes partly cut"]);
    expect(texts(card([shape(1, "area", "notCut"), shape(2, "area", "notCut"), shape(3, "area", "notCut"), shape(4, "hole", "inPart")]))).toEqual(["3 shapes not cut, 1 partly cut"]);
  });

  it("has the ways through among the other shapes, with their own word in the hover", () => {
    const c = card([shape(1, "area", "notCut", wall(0)), shape(2, "hole", "notCut", wall(0)), shape(3, "area", "inPart", wall(2)), shape(4, "area", "notCut")]);
    expect(texts(c)).toEqual(["3 shapes not cut, 1 partly cut"]);
    expect(lines(c)[0].title).toContain("Not cut: 2 ways through, 1 area.");
    expect(lines(c)[0].title).toContain("Partly cut: 1 way through.");
    expect(lines(c)[0].go).toEqual({ to: "shapes", ids: [1, 2, 4, 3] });
  });

  describe("the outline, in one line", () => {
    it("is no news where it is free", () => {
      expect(texts(card([shape(1, "outline", "cut", wall(0))]))).toEqual(["The stock is as the model has it"]);
    });

    it("is still held, in places, plainly not yet free", () => {
      expect(texts(card([shape(1, "outline", "inPart", wall(4))]))).toEqual(["Outline still held in 4 places"]);
      expect(texts(card([shape(1, "outline", "inPart", wall(1))]))).toEqual(["Outline still held in 1 place"]);
      expect(texts(card([shape(1, "outline", "inPart", wall(0))]))).toEqual(["Outline still held"]);
      expect(lines(card([shape(5, "outline", "inPart", wall(2))]))[0].go).toEqual({ to: "shapes", ids: [5] });
    });

    it("is not cut", () => {
      expect(texts(card([shape(1, "outline", "notCut", wall(0))]))).toEqual(["Outline not cut"]);
    });

    it("is said as the worse of the two where both are true of it", () => {
      const c = card([shape(1, "outline", "inPart", wall(3)), shape(2, "outline", "notCut", wall(0))]);
      expect(texts(c)).toEqual(["Outline not cut"]);
      expect(lines(c)[0].go).toEqual({ to: "shapes", ids: [2] });
    });

    it("is one line next to one for the rest", () => {
      expect(texts(card([shape(1, "outline", "notCut", wall(0)), shape(2, "area", "notCut")]))).toEqual(["Outline not cut", "1 shape not cut"]);
    });
  });

  describe("a part whose layer is hidden", () => {
    const hidden = { ...project, design: { models: [model, other], layers: [{ id: 0, name: "L" }, { id: 5, name: "Part", locked: true, hidden: true, model: 1 }], regions: [{ id: 1, layer: 5 }, { id: 2, layer: 5 }, { id: 3, layer: 0 }] } as unknown as Design } as Project;

    it("has lines that are no buttons, and says why on hover", () => {
      const c = card([shape(1, "outline", "notCut", wall(0)), shape(2, "area", "notCut")], hidden);
      expect(texts(c)).toEqual(["Outline not cut", "1 shape not cut"]);
      for (const line of lines(c)) {
        expect(line.go).toBeUndefined();
        expect(line.title).toContain("The part's layer is hidden, so they cannot be lit.");
      }
    });

    it("lights the shapes that can be, where only some are on a hidden layer", () => {
      const c = card([shape(1, "area", "notCut"), shape(3, "area", "notCut")], hidden);
      expect(lines(c)[0].go).toEqual({ to: "shapes", ids: [3] });
      expect(lines(c)[0].title).not.toContain("hidden");
    });
  });
});

describe("parts that overlap, in one line", () => {
  const overlap = { models: [1, 2], area: 30.46, at: [5, 6], cells: 9 } as Overlap;
  const both = [part(), part({ model: 2, name: "Bracket" })];

  it("is a check on both parts' cards, with the other's name and the area", () => {
    const r = result(both, { overlaps: [overlap] });
    expect(lines(cardOf(worked(r), project, model))[0]).toMatchObject({ key: "overlap", text: 'Overlaps "Bracket": 30.5 mm²', tone: "check" });
    expect(lines(cardOf(worked(r), project, other))[0]).toMatchObject({ text: 'Overlaps "Block": 30.5 mm²', tone: "check" });
    expect(lines(cardOf(worked(r), project, model))[0].go).toBeUndefined();
  });

  it("is one line for several parts, with their names and areas on hover", () => {
    const more = { ...overlap, models: [3, 1], area: 4 } as Overlap;
    const p = { ...project, design: { models: [model, other, { id: 3, name: "Wedge" }] } } as unknown as Project;
    const r = result(both, { overlaps: [overlap, more] });
    const line = lines(cardOf(worked(r, p), p, model))[0];
    expect(line.text).toBe("Overlaps 2 parts");
    expect(line.title).toContain('"Bracket", about 30.5 mm²');
    expect(line.title).toContain('"Wedge", about 4.0 mm²');
  });

  it("tells two parts of one name apart by where each lies, on the card and on hover", () => {
    const twins = { ...project, design: { models: [{ ...model, name: "test-part.step", at: [50, 30] }, { ...other, name: "test-part.step", at: [120.04, 30.26] }] } } as unknown as Project;
    const r = result(both, { overlaps: [overlap] });
    const line = lines(cardOf(worked(r, twins), twins, model))[0];
    expect(line.text).toBe('Overlaps "test-part.step", the one 120 mm from the left, 30.3 mm from the front: 30.5 mm²');
    expect(line.title).toContain('"test-part.step", the one 120 mm from the left, 30.3 mm from the front, about 30.5 mm²');
    expect(lines(cardOf(worked(r, twins), twins, other))[0].text).toBe('Overlaps "test-part.step", the one 50 mm from the left, 30 mm from the front: 30.5 mm²');
    // Three parts, two of one name: only those that share are told by place.
    const three = { ...project, design: { models: [...(twins.design!.models ?? []), { id: 3, name: "Wedge", at: [1, 1] }] } } as unknown as Project;
    const more = result(both, { overlaps: [{ ...overlap, models: [1, 3] }] });
    expect(lines(cardOf(worked(more, three), three, model))[0].text).toBe('Overlaps "Wedge": 30.5 mm²');
  });

  it("is on neither where the parts do not overlap, or the older core does not say", () => {
    expect(texts(cardOf(worked(result(both)), project, model))).toEqual(["The stock is as the model has it"]);
    expect(texts(cardOf(worked(result(both, { overlaps: [{ ...overlap, models: [2, 3] }] })), project, model))).toEqual(["The stock is as the model has it"]);
  });

  it("names a part that is gone as another part, and says a large area in whole mm²", () => {
    const r = result([part()], { overlaps: [{ ...overlap, models: [1, 9], area: 1234.6 }] });
    expect(texts(cardOf(worked(r), project, model))).toEqual(["Overlaps another part: 1235 mm²"]);
    expect(texts(cardOf(worked(result([part()], { overlaps: [{ ...overlap, area: 0.04 }] })), project, model))).toEqual(['Overlaps "Bracket": under 0.1 mm²']);
  });
});

/** The reducer's state with a part's shapes on a locked layer of its own, as a part has them. */
function drawn(change: Partial<AppState> = {}, layers: Design["layers"] = [{ id: 0, name: "Layer 1" }, { id: 5, name: "Block", locked: true, model: 1 }]): AppState {
  const design = {
    width: 100,
    height: 100,
    models: [model],
    layers,
    regions: [
      { id: 1, outer: [[0, 0], [10, 0], [10, 10], [0, 10]], holes: [], layer: 0 },
      { id: 2, outer: [[0, 0], [10, 0], [10, 10], [0, 10]], holes: [], layer: 5 },
    ],
  } as unknown as Design;
  return { ...start, project: { ...project, design }, ...change };
}
const run = (state: AppState, actions: Action[]) => actions.reduce(reducer, state);

describe("where a click leads", () => {
  const still = { arranging: false, activeStepId: null };

  it("shows the stock at the point, with the colours on where there are any", () => {
    expect(goActions({ to: "stock", at: 2, colours: true }, still)).toEqual([{ type: "setStage", stage: "timeline" }, { type: "setTimelineAt", at: 2 }, { type: "setStockAgainst", on: true }]);
    expect(goActions({ to: "stock", at: 2, colours: false }, still)).toEqual([{ type: "setStage", stage: "timeline" }, { type: "setTimelineAt", at: 2 }]);
  });

  it("leaves the editing of the drawing as the stage tabs leave it, and the stock is shown", () => {
    const editing = drawn({ arranging: true, drawTool: "line", stage: "drawing", timeline: { project, result: result([part()]), errors: [] } as never });
    const after = run(editing, goActions({ to: "stock", at: 2, colours: true }, { arranging: true, activeStepId: null }));
    expect(after).toMatchObject({ stage: "timeline", timelineAt: 2, stockAgainst: true, arranging: true, drawTool: "line" });
    // The stage tabs do the same: only the stage is set.
    expect(run(editing, [{ type: "setStage", stage: "timeline" }])).toMatchObject({ stage: "timeline", arranging: true, drawTool: "line" });
  });

  it("lights the shapes in the drawing", () => {
    expect(goActions({ to: "shapes", ids: [4, 7] }, still)).toEqual([{ type: "setStage", stage: "drawing" }, { type: "setSelection", ids: [4, 7] }]);
  });

  it("selects the shapes of a part, on a locked layer, though the drawing was being edited", () => {
    // What the click did before: the locked layer's shapes were not picked while editing.
    const editing = drawn({ arranging: true, stage: "timeline" });
    expect(run(editing, [{ type: "setSelection", ids: [2, 1] }]).selection).toEqual([1]);
    const clicked = run(editing, goActions({ to: "shapes", ids: [2] }, { arranging: true, activeStepId: null }));
    expect(clicked).toMatchObject({ arranging: false, drawTool: null, stage: "drawing", selection: [2] });
  });

  it("selects them from the stock, with a draw tool on, and with a step open", () => {
    const busy = drawn({ arranging: true, drawTool: "rect" as never, stage: "timeline", activeStepId: "a" });
    const clicked = run(busy, goActions({ to: "shapes", ids: [2, 1] }, { arranging: true, activeStepId: "a" }));
    expect(clicked).toMatchObject({ arranging: false, drawTool: null, activeStepId: null, stage: "drawing", selection: [2, 1] });
    // With a step open and no editing: the step is closed, so that the drawing shows them as they are.
    const open = drawn({ stage: "timeline", activeStepId: "a" });
    expect(run(open, goActions({ to: "shapes", ids: [2] }, { arranging: false, activeStepId: "a" }))).toMatchObject({ activeStepId: null, stage: "drawing", selection: [2] });
  });

  it("selects nothing on a hidden layer, which is why the line is no button there", () => {
    const hiddenLayers = [{ id: 0, name: "Layer 1" }, { id: 5, name: "Block", locked: true, hidden: true, model: 1 }];
    const state = drawn({ stage: "drawing" }, hiddenLayers);
    expect(run(state, [{ type: "setSelection", ids: [2] }]).selection).toEqual([]);
    const c = cardOf(worked(result([part({ shapes: [shape(2, "area", "notCut")] })]), state.project), state.project, model);
    expect(lines(c)[0].go).toBeUndefined();
  });
});
