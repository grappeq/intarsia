// What a list that turns the material says of a part and of its steps: the cases are the two the core's test builds, a plate in a
// stock turned over about Y: one where a web of 0.36 mm stands between the cuts, and one where they meet and the plate hangs on four
// tabs, one cut to 0.4 of 1.0 mm from side 2. And a list with no turn, which says what it always said.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Joint, PartChecked, PlacedModel, Project, StockTimeline, TimelineStep } from "../core/types";
import { cardOf, lineOf, partLines, type Card, type CardLine } from "./partCard";
import { joinedRow, leftBetweenRow, mmOne, mmShort, shortOfWords, sideRows, stepAfterWords, stillJoinedRow, tabsHeldWords, toWords, type Say } from "./between";

const model = { id: 1, name: "plate.step" } as unknown as PlacedModel;
const project = {
  id: "p",
  name: "P",
  design: { models: [model], regions: [], layers: [] },
  steps: [
    { id: "one", name: "Ends, top half" },
    { id: "long", name: "Long sides" },
    { id: "t", name: "Turn over" },
    { id: "two", name: "Ends, back half" },
    { id: "four", name: "Rebate back" },
  ],
} as unknown as Project;

const found = (most: number) => ({ most, at: [10, 20] as [number, number], area: 12, cells: 40 });
const none = { left: null, leftSloped: null, cutInto: null };
const side = (n: number, change: Record<string, unknown> = {}) => ({ side: n, sideName: `side ${n}`, face: n === 2 ? "bottom" : "top", tied: null, drawn: null, end: none, ...change });
function part(change: Partial<PartChecked> = {}): PartChecked {
  return { model: 1, name: "plate.step", unchecked: null, why: null, cells: 100, end: none, tied: null, drawn: null, ...change };
}
const tab = (at: [number, number], more: Partial<Joint> = {}): Joint => ({ kind: "tab", at, length: 3, thickest: 1, thinnest: 1, stepId: "long", asCut: 1, left: 1, ...more });
const other = (at: [number, number]): Joint => ({ kind: "other", at, length: 8, thickest: 0.36, thinnest: 0.36 });

/** The web case: 0.36 mm stands between the cuts along both ends, 2 places, and joins the plate; 2 other places and 4 tabs hold it. */
const web = part({
  sides: [side(1), side(2)] as never,
  leftBetween: {
    places: 2,
    thickest: 0.36,
    at: [5, 30],
    area: 20,
    between: [1, 2],
    lastCut: { stepId: "two", side: 2, shortBy: 0.36, meets: 3 },
    largest: [],
  },
  stillJoined: { places: 6, tabs: 4, others: 2, thinnest: 0.36, list: [tab([30, 10]), tab([32, 50]), other([5, 30]), other([115, 30])], more: 2 },
});

/** The meeting case: no web; four tabs, one thinned to 0.4 of 1.0 mm from side 2. */
const meeting = part({
  sides: [side(1), side(2)] as never,
  stillJoined: {
    places: 4,
    tabs: 4,
    others: 0,
    thinnest: 0.4,
    list: [tab([30, 10], { left: 0.4, thinnest: 0.4, cutIntoFrom: 2, cutIntoBy: "four" }), tab([60, 10]), tab([30, 50]), tab([60, 50])],
    more: 0,
  },
});

const result = (models: PartChecked[], more: Partial<StockTimeline> = {}) =>
  ({ steps: project.steps.map((s) => ({ stepId: s.id })), models, smallest: 0.05, snapshots: [{}, { against: new Float32Array(4) }, {}, {}, {}, {}], ...more }) as unknown as StockTimeline;
const card = (p: PartChecked): Card => cardOf({ project, result: result([p]) }, project, model);
const lines = (c: Card): CardLine[] => {
  if (c.state !== "checked") throw new Error(`not checked: ${c.state}`);
  return c.lines;
};

describe("the numbers said", () => {
  it("drops a trailing zero, or keeps one decimal where two thicknesses sit side by side", () => {
    expect([mmShort(0.36), mmShort(3), mmShort(0.4), mmShort(0.3600001)]).toEqual(["0.36", "3", "0.4", "0.36"]);
    expect([mmOne(1), mmOne(0.4), mmOne(0.36)]).toEqual(["1.0", "0.4", "0.36"]);
  });
});

describe("a list with a web between the sides", () => {
  it("leads the card with the ▲ row, and says the step that fell short on hover", () => {
    const rows = lines(card(web));
    expect(rows[0]).toMatchObject({ key: "between", tone: "check", text: "Left between the sides: up to 0.36 mm in 2 places", go: { to: "stock", at: 5 } });
    expect(rows[0].title).toContain('"Ends, back half", stops 0.36 mm short of the cut from side 1');
    expect(rows[0].title).toContain("a depth of 3 mm meets it");
    expect(rows[0].title).toContain("The file is still given.");
  });

  it("is the part's line over the 3D view", () => {
    const shown = partLines({ project, result: result([web]) }, project);
    expect(shown).toHaveLength(1);
    expect(shown[0]).toMatchObject({ tone: "check", text: "Left between the sides: up to 0.36 mm in 2 places" });
    expect(shown[0].title).toContain("0.36 mm");
  });

  it("opens what joins as a table: the row, its places, and how many more there are", () => {
    const joined = lines(card(web)).find((l) => l.key === "joined")!;
    expect(joined.text).toBe("Still joined in 6 places: 4 tabs, 2 others");
    expect(joined.table!.rows).toEqual([
      { what: "Tab", at: "X 30, Y 10", thick: "1.0 mm" },
      { what: "Tab", at: "X 32, Y 50", thick: "1.0 mm" },
      { what: "Other material, 8 mm long", at: "X 5, Y 30", thick: "0.36 mm" },
      { what: "Other material, 8 mm long", at: "X 115, Y 30", thick: "0.36 mm" },
    ]);
    expect(joined.table!.more).toBe(2);
    expect(joined.table!.model).toBe(0);
  });

  it("says a length short: whole millimetres from ten, a tenth below", () => {
    const rows = [{ ...other([5, 30]), length: 39.96 }, { ...other([5, 30]), length: 2.54 }].map(joinedRow);
    expect(rows.map((r) => r.what)).toEqual(["Other material, 40 mm long", "Other material, 2.5 mm long"]);
  });

  it("names the part's index among the models, as the rings number it", () => {
    const second = { ...part(), model: 2 } as PartChecked;
    const both = cardOf({ project, result: result([part(), { ...web, model: 1 }, second].reverse()) }, project, model);
    expect(lines(both).find((l) => l.key === "joined")!.table!.model).toBe(1);
  });

  it("takes the place of the outline row, and says nothing of the rows of the whole list", () => {
    const shapes = [{ shape: 1, kind: "outline", verdict: "inPart", cells: 4, share: 0.5, wall: { places: 3, held: 1, length: 4 } }] as never;
    const keys = lines(card({ ...web, shapes, tied: { ...found(2), stepId: "one" }, end: { left: found(1), leftSloped: null, cutInto: null } })).map((l) => l.key);
    expect(keys).not.toContain("held");
    expect(keys).not.toContain("tied");
    expect(keys).not.toContain("left");
    expect(keys).toContain("joined");
  });
});

describe("a list where the cuts meet", () => {
  it("has no ▲ row; the plate's line says what still joins it, the thinnest with it", () => {
    const c = card(meeting);
    expect(lines(c).some((l) => l.tone === "check")).toBe(false);
    expect(lineOf(c)).toMatchObject({ key: "joined", tone: "plain", text: "Still joined in 4 places: 4 tabs, the thinnest 0.4 mm" });
    expect(partLines({ project, result: result([meeting]) }, project)[0].text).toBe("Still joined in 4 places: 4 tabs, the thinnest 0.4 mm");
  });

  it("reads a tab cut into as what is left of what it was cut at", () => {
    const rows = lines(card(meeting)).find((l) => l.key === "joined")!.table!.rows;
    expect(rows[0]).toEqual({ what: "Tab, cut into from side 2", at: "X 30, Y 10", thick: "0.4 of 1.0 mm" });
    expect(rows[1].thick).toBe("1.0 mm");
  });

  it("says both sides are as the part has them in one quiet line", () => {
    const rows = lines(card(meeting));
    expect(rows.find((l) => l.key === "sides-clean")).toMatchObject({ tone: "quiet", text: "Both sides are as the part has them" });
  });
});

describe("a side that has something to say", () => {
  const two = part({
    sides: [
      side(1, { end: { left: found(0.3), leftSloped: null, cutInto: null }, places: { count: 4, area: 3, largest: [] } }),
      side(2, { tied: { ...found(0.2), stepId: "four" }, end: { left: null, leftSloped: null, cutInto: found(0.2) } }),
    ] as never,
    tied: { ...found(0.2), stepId: "four" },
    stillJoined: { places: 1, tabs: 1, others: 0, thinnest: 1, list: [tab([30, 10])], more: 0 },
  });

  it("names the side at the start of each row, faults first, and no quiet line", () => {
    const rows = lines(card(two));
    expect(rows[0]).toMatchObject({ tone: "check", text: 'Side 2 · Cut into by "Rebate back": up to 0.2 mm' });
    expect(rows.map((l) => l.text)).toContain("Side 1 · Material left: up to 0.3 mm in 4 places");
    expect(rows.some((l) => l.key === "sides-clean")).toBe(false);
    // The cut a named step accounts for is not said as cut by no step known.
    expect(rows.some((l) => l.text.includes("by no step known"))).toBe(false);
  });

  it("says a cut no step named accounts for", () => {
    const rows = lines(card(part({ sides: [side(1), side(2, { end: { left: null, leftSloped: null, cutInto: found(0.5) } })] as never })));
    expect(rows.map((l) => l.text)).toContain("Side 2 · Cut into, by no step known: up to 0.5 mm");
  });
});

describe("a part cut loose and a list with no turn", () => {
  it("keeps what a part cut loose says today", () => {
    const loose = lines(card({ ...web, cutLoose: { stepId: "two", at: [1, 2], area: 5 }, stillJoined: { places: 0, tabs: 0, others: 0, thinnest: null, list: [], more: 0 } } as never));
    expect(loose[0].text).toBe('Cut loose by "Ends, back half": nothing holds it');
    expect(loose.some((l) => l.key === "joined")).toBe(false);
  });

  it("says what it said: no turn, no new rows, the outline's row stays", () => {
    const shapes = [{ shape: 1, kind: "outline", verdict: "inPart", cells: 4, share: 0.5, wall: { places: 3, held: 1, length: 4 } }] as never;
    const rows = lines(card(part({ shapes, tied: { ...found(2), stepId: "one" } })));
    expect(rows.map((l) => l.text)).toEqual(['Cut into by "Ends, top half": up to 2.0 mm', "Outline held in 3 places"]);
    expect(lines(card(part())).map((l) => l.text)).toEqual(["The stock is as the part has it"]);
  });
});

describe("a step that stops short, and a step with tabs", () => {
  it("says how far short and what depth meets it", () => {
    expect(shortOfWords({ fromSide: 1, places: 2, shortBy: 0.36, meets: 3, at: [5, 30] })).toBe("0.36 mm short of the cut from side 1. 3 mm meets it.");
    expect(shortOfWords(undefined)).toBeNull();
  });

  it("says the tabs cut into, from which side, and what is left", () => {
    expect(tabsHeldWords({ tabs: 4, whole: 3, gone: 0, cutInto: [{ at: [30, 10], asCut: 1, left: 0.4, side: 2, stepId: "four" }], more: 0 })).toEqual({
      text: "After the last step: 1 of 4 tabs cut into from side 2, 0.4 mm left.",
      warn: false,
    });
    expect(tabsHeldWords({ tabs: 4, whole: 4, gone: 0, cutInto: [], more: 0 })).toBeNull();
    expect(tabsHeldWords(undefined)).toBeNull();
  });

  it("warns only where nothing is left of a tab", () => {
    const said = tabsHeldWords({ tabs: 4, whole: 2, gone: 1, cutInto: [{ at: [30, 10], asCut: 1, left: null, side: 2 }, { at: [60, 10], asCut: 1, left: 0.5, side: 3 }], more: 0 });
    expect(said).toEqual({ text: "After the last step: 2 of 4 tabs cut into from sides 2 and 3, nothing left of 1 of them.", warn: true });
  });

  it("is read from the step of the stock worked out for the project as it is now only", () => {
    const steps = [{ stepId: "two", shortOf: { fromSide: 1, places: 2, shortBy: 0.36, meets: 3, at: [5, 30] } }, { stepId: "long" }] as unknown as TimelineStep[];
    const timeline = { project, result: { steps } };
    expect(stepAfterWords(timeline, project, "two").short).toBe("0.36 mm short of the cut from side 1. 3 mm meets it.");
    expect(stepAfterWords(timeline, project, "long")).toEqual({ short: null, tabs: null });
    expect(stepAfterWords(timeline, { ...project }, "two").short).toBeNull();
    expect(stepAfterWords(null, project, "two").short).toBeNull();
    expect(stepAfterWords({ project, result: null }, project, "two").short).toBeNull();
  });
});

describe("what the core gave for the web case, said", () => {
  it("has the quiet line beside the web's row where no side has anything to say", () => {
    // What the core gives: every side's `end` null all through, `places` none.
    const rows = lines(card(web));
    expect(rows[0].key).toBe("between");
    expect(rows.find((l) => l.key === "sides-clean")).toMatchObject({ tone: "quiet", text: "Both sides are as the part has them" });
    expect(rows.some((l) => l.key.startsWith("side1") || l.key.startsWith("side2"))).toBe(false);
  });

  it("does not say a side's material left again where it is only the web", () => {
    const onlyWeb = part({
      sides: [side(1, { end: { left: found(0.36), leftSloped: null, cutInto: null } }), side(2)] as never,
      leftBetween: web.leftBetween,
      stillJoined: web.stillJoined,
    });
    const rows = lines(card(onlyWeb));
    expect(rows.some((l) => l.text.includes("Material left"))).toBe(false);
    expect(rows.some((l) => l.key === "sides-clean")).toBe(true);
    // Material left that is more than the web is said.
    const more = part({ sides: [side(1, { end: { left: found(0.5), leftSloped: null, cutInto: null } }), side(2)] as never, leftBetween: web.leftBetween });
    const said = lines(card(more));
    expect(said.map((l) => l.text)).toContain("Side 1 · Material left: up to 0.5 mm");
    expect(said.some((l) => l.key === "sides-clean")).toBe(false);
  });
});

describe("a list with three sides", () => {
  it("says every side is as the part has it, with a middle side that has no end", () => {
    const three = part({ sides: [side(1), { ...side(2), end: undefined }, side(3)] as never, stillJoined: { places: 1, tabs: 1, others: 0, thinnest: 1, list: [tab([30, 10])], more: 0 } });
    const rows = lines(card(three));
    expect(rows.find((l) => l.key === "sides-clean")?.text).toBe("Every side is as the part has it");
  });

  it("names each side that has something to say, a middle side with no end saying nothing", () => {
    const three = part({
      sides: [side(1), { ...side(2), end: undefined }, side(3, { drawn: { ...found(0.4), stepId: "four" }, end: { left: found(0.2), leftSloped: null, cutInto: null } })] as never,
    });
    const texts = lines(card(three)).map((l) => l.text);
    expect(texts).toContain('Side 3 · Cut as drawn by "Rebate back": up to 0.4 mm');
    expect(texts).toContain("Side 3 · Material left: up to 0.2 mm");
    expect(texts.some((t) => t.startsWith("Side 2"))).toBe(false);
  });

  it("says the sides a tab was cut into from", () => {
    expect(tabsHeldWords({ tabs: 4, whole: 2, gone: 0, cutInto: [{ at: [1, 1], asCut: 1, left: 0.4, side: 2 }, { at: [2, 1], asCut: 1, left: 0.6, side: 3 }], more: 0 })?.text).toBe(
      "After the last step: 2 of 4 tabs cut into from sides 2 and 3, the least left 0.4 mm.",
    );
  });
});

describe("a tab, cut into or not", () => {
  it("reads as its thickness where the core does not say it was cut into, whatever lies round it", () => {
    expect(joinedRow(tab([30, 10], { thinnest: 0.9, left: 1 })).thick).toBe("1.0 mm");
    expect(joinedRow(tab([30, 10], { thinnest: 0.9, left: undefined })).thick).toBe("1.0 mm");
    expect(joinedRow(tab([30, 10], { thinnest: 0.9, left: 0.9 })).thick).toBe("1.0 mm");
  });

  it("reads as x of y where it was cut into, and as nothing left where it is gone", () => {
    expect(joinedRow(tab([30, 10], { left: 0.4, cutIntoFrom: 2 })).thick).toBe("0.4 of 1.0 mm");
    expect(joinedRow(tab([30, 10], { left: 0, cutIntoFrom: 2 })).thick).toBe("nothing left of 1.0 mm");
  });
});

describe("a list of tabs cut into that is cut short", () => {
  it("says only the counts, which are of all of them, where more are behind", () => {
    const said = tabsHeldWords({ tabs: 20, whole: 5, gone: 0, cutInto: [{ at: [1, 1], asCut: 1, left: 0.6, side: 2 }], more: 14 });
    expect(said).toEqual({ text: "After the last step: 15 of 20 tabs cut into.", warn: false });
  });

  it("still says how many are gone, which is of all of them", () => {
    expect(tabsHeldWords({ tabs: 20, whole: 5, gone: 3, cutInto: [{ at: [1, 1], asCut: 1, left: null, side: 2 }], more: 14 })?.warn).toBe(true);
  });
});

describe("thicknesses read from a cut on an edge, on the lines there are", () => {
  const say = { names: new Map([["two", "Ends, back half"]]), quoted: (n: string) => `"${n}"`, toEnd: { to: "stock", at: 3 } } as unknown as Say;
  const between = { places: 1, thickest: 0.36, at: [5, 30] as [number, number], area: 4, between: [1, 2] as [number, number], lastCut: null, largest: [] };

  it("rounds how far it is said to up, as the core's words do, and says nothing where exact", () => {
    expect([toWords(0.1), toWords(0.1234), toWords(0.2), toWords(undefined)]).toEqual([", to 0.1 mm", ", to 0.13 mm", ", to 0.2 mm", ""]);
  });

  it("adds the thinnest left between to the line and keeps up to the thickest, with its title", () => {
    const plain = leftBetweenRow(between, say)!;
    expect(plain).toMatchObject({ tone: "check", text: "Left between the sides: up to 0.36 mm in 1 place" });
    const two = { ...between, places: 2, thickest: 2, lastCut: { stepId: "two", side: 2, shortBy: 2, meets: 3 } };
    const exact = leftBetweenRow(two, say)!;
    const edge = leftBetweenRow({ ...two, thinnest: 0.4, saidTo: 0.1, thinnestAt: [50, 3] }, say)!;
    expect(edge.text).toBe("Left between the sides: up to 2 mm in 2 places, the thinnest 0.4 mm, to 0.1 mm");
    // The title, the place and the last cut are the thickest's.
    expect(edge.title).toBe(exact.title);
    expect(edge.title).toContain("2 places, the thickest 2 mm at X 5.0 Y 30.0");
    expect(edge.title).toContain("stops 2 mm short of the cut from side 1");
    const thin = leftBetweenRow({ ...two, thinnest: 0.1, saidTo: 0.1, perhapsCutThrough: true }, say)!;
    expect(thin).toMatchObject({ tone: "check", text: "Left between the sides: up to 2 mm in 2 places, the thinnest 0.1 mm, to 0.1 mm, perhaps cut through" });
  });

  it("says how far up to is said to where an edge's cut made an end of the thickest", () => {
    const two = { ...between, places: 2, thickest: 2 };
    const exact = leftBetweenRow(two, say)!;
    const row = leftBetweenRow({ ...two, thickestSaidTo: 0.1, thinnest: 0.4, saidTo: 0.1 }, say)!;
    expect(row.text).toBe("Left between the sides: up to 2 mm, to 0.1 mm in 2 places, the thinnest 0.4 mm, to 0.1 mm");
    expect(row.title).toContain("the thickest 2 mm, to 0.1 mm, at X 5.0 Y 30.0");
    expect(exact.text).toBe("Left between the sides: up to 2 mm in 2 places");
    expect(exact.title).toContain("the thickest 2 mm at X 5.0 Y 30.0");
  });

  it("says the thinnest stands beside a break only where the place it stands at is listed and says so", () => {
    const at: [number, number] = [50, 3];
    const place = { thickest: 1.5, thinnest: 0.1, saidTo: 0.1, at, area: 4, cells: 4, between: [2, 2] as [number, number], lastCut: null };
    const edge = { ...between, places: 2, thickest: 2, thinnest: 0.1, saidTo: 0.1, thinnestAt: at, perhapsCutThrough: true };
    const text = (largest: unknown[]) => leftBetweenRow({ ...edge, largest } as never, say)!.text;
    const plain = "Left between the sides: up to 2 mm in 2 places, the thinnest 0.1 mm, to 0.1 mm, perhaps cut through";
    expect(text([{ ...place, brokenIntoBeside: true }])).toBe("Left between the sides: up to 2 mm in 2 places, the thinnest 0.1 mm, to 0.1 mm, beside a break into the cut from an edge, perhaps cut through");
    expect(text([place])).toBe(plain);
    expect(text([])).toBe(plain);
    // A break beside another place says nothing of the thinnest.
    expect(text([place, { ...place, thinnest: 0.3, at: [9, 9], brokenIntoBeside: true }])).toBe(plain);
  });

  it("says how far the last cut's figure is said to where the thickest place is against an edge's cut", () => {
    const lastCut = { stepId: "two", side: 2, shortBy: 0.4, saidTo: 0.1, meets: 3 };
    const row = leftBetweenRow({ ...between, thickest: 2, thinnest: 0.4, saidTo: 0.1, lastCut }, say)!;
    expect(row.title).toContain("stops 0.4 mm, to 0.1 mm, short of the cut from side 1");
  });

  it("does not say a side's material left again where it is the thickest, whatever the thinnest is", () => {
    const sides = [{ side: 1, sideName: "side 1", face: "top", tied: null, drawn: null, end: { left: { most: 0.36, at: [5, 30], area: 4 }, leftSloped: null, cutInto: null } }] as never;
    const full = { ...say, unaccounted: () => null } as Say;
    expect(sideRows(sides, full, { ...between, thinnest: 0.1, saidTo: 0.1 }).facts).toEqual([]);
    expect(sideRows(sides, full, { ...between, thickest: 2, thinnest: 0.36 }).facts).toHaveLength(1);
  });

  it("says a joint's thickness with how far it is said to, and a tab's left", () => {
    expect(joinedRow(other([5, 30])).thick).toBe("0.36 mm");
    expect(joinedRow({ ...other([5, 30]), saidTo: 0.1, thickestSaidTo: 0.1 }).thick).toBe("0.36 mm, to 0.1 mm");
    expect(joinedRow({ ...other([5, 30]), thinnest: 0.1, saidTo: 0.2, perhapsCutThrough: true }).thick).toBe("0.1 to 0.36 mm, to 0.2 mm, perhaps cut through");
    expect(joinedRow(tab([30, 10], { left: 0.4, cutIntoFrom: 2, leftSaidTo: 0.1 })).thick).toBe("0.4 of 1.0 mm, to 0.1 mm");
    expect(joinedRow(tab([30, 10], { left: 0.08, cutIntoFrom: 2, leftSaidTo: 0.1 })).thick).toBe("0.08 of 1.0 mm, to 0.1 mm, perhaps cut through");
  });

  it("warns on the still joined line where a place is perhaps cut through", () => {
    const joined = { places: 2, tabs: 0, others: 2, thinnest: 0.36, list: [other([5, 30])], more: 0 };
    expect(stillJoinedRow(joined, say)).toMatchObject({ tone: "plain", text: "Still joined in 2 places: 2 others", lineText: "Still joined in 2 places: 2 others, the thinnest 0.36 mm" });
    expect(stillJoinedRow({ ...joined, thinnest: 0.1, saidTo: 0.1, list: [{ ...other([5, 30]), perhapsCutThrough: true }] }, say)).toMatchObject({
      tone: "check",
      text: "Still joined in 2 places: 2 others, some perhaps cut through",
      lineText: "Still joined in 2 places: 2 others, the thinnest 0.1 mm, to 0.1 mm, some perhaps cut through",
    });
  });

  it("says how far short with what it is said to", () => {
    expect(shortOfWords({ fromSide: 3, places: 1, shortBy: 0.4, saidTo: 0.1, meets: 3, at: [5, 30] })).toBe("0.4 mm, to 0.1 mm, short of the cut from side 3. 3 mm meets it.");
  });

  it("says what is left of a tab with how far, and warns where it is perhaps cut through", () => {
    const one = (more: object) => ({ tabs: 4, whole: 3, gone: 0, cutInto: [{ at: [30, 10] as [number, number], asCut: 1, left: 0.4, side: 3, ...more }], more: 0 });
    expect(tabsHeldWords(one({ saidTo: 0.1 }))).toEqual({ text: "After the last step: 1 of 4 tabs cut into from side 3, 0.4 mm, to 0.1 mm, left.", warn: false });
    expect(tabsHeldWords(one({ left: 0.08, saidTo: 0.1, perhapsCutThrough: true }))).toEqual({ text: "After the last step: 1 of 4 tabs cut into from side 3, 0.08 mm, to 0.1 mm, left, perhaps cut through.", warn: true });
    const two = { tabs: 4, whole: 2, gone: 0, more: 0, cutInto: [{ at: [1, 1] as [number, number], asCut: 1, left: 0.08, saidTo: 0.1, perhapsCutThrough: true, side: 3 }, { at: [2, 1] as [number, number], asCut: 1, left: 0.6, side: 3 }] };
    expect(tabsHeldWords(two)).toEqual({ text: "After the last step: 2 of 4 tabs cut into from side 3, the least left 0.08 mm, to 0.1 mm, 1 perhaps cut through.", warn: true });
    expect(tabsHeldWords({ ...two, tabs: 20, more: 5, whole: 13 })).toEqual({ text: "After the last step: 7 of 20 tabs cut into, some perhaps cut through.", warn: true });
  });
});
