import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import { cardGroups, helpOf, type CardGroups, type GroupsOf } from "./cardGroups";
import { partWhereRows, type CardLine } from "./partCard";

const line = (key: string, tone: CardLine["tone"] = "plain", more: Partial<CardLine> = {}): CardLine => ({ key, tone, text: key, ...more });
const none: GroupsOf = { card: { state: "nothing" }, marks: [], sits: [], unread: "", writing: false, grooves: [], unreached: null, where: [] };
const of = (lines: CardLine[], more: Partial<GroupsOf> = {}) => cardGroups({ ...none, card: { state: "checked", lines }, ...more });
const ids = (groups: CardGroups) => Object.fromEntries(Object.entries(groups).map(([name, rows]) => [name, rows.map((r: { id: string }) => r.id.replace(/^line-/, ""))]));
const empty = { quiet: [], look: [], left: [], holding: [], drawn: [], other: [], details: [] };

describe("the groups of a part's opened row", () => {
  it.each([
    ["quiet", ["none", "sides-clean", "side2-clean"]],
    ["look", ["tocut", "tocut-side2", "from-side", "sides-more", "not-checked", "not-checked-round", "not-checked-not-made", "not-checked-slant", "between-unsaid", "joined-unsaid"]],
    ["left", ["left", "sloped", "side2-left", "side2-drill-left", "side2-sloped", "otherSteps", "overOutline"]],
    ["holding", ["held", "joined", "parted"]],
    ["drawn", ["drawn", "drawnRound", "side2-drawn"]],
  ] as const)("put under %s the lines of its keys, in the order the card has them", (group, keys) => {
    for (const tone of ["plain", "quiet"] as const) {
      expect(ids(of(keys.map((key) => line(key, tone))))).toEqual({ ...empty, [group]: keys });
    }
  });

  it("put every line marked as a warning under what needs a look, cut loose first of all and in danger", () => {
    const keys = ["tied", "faced", "cut", "tiedRound", "drawnRound", "overlap", "between", "side2-tied", "side2-faced", "side2-cut", "joined", "parted", "not-checked", "some-new-key", "loose"];
    const groups = of(keys.map((key) => line(key, "check")));
    expect(ids(groups)).toEqual({ ...empty, look: ["loose", ...keys.slice(0, -1)] });
    expect(groups.look.map((r) => r.tone)).toEqual(["danger", ...keys.slice(1).map(() => "warn")]);
  });

  it("order what needs a look: warnings first, then the rest, what was not checked last", () => {
    const groups = of([line("tied", "check"), line("tocut"), line("from-side"), line("not-checked", "quiet"), line("sides-more", "quiet")], {
      writing: true,
      unread: "STEP file missing",
      sits: [{ model: 1, kind: "tooHigh", text: "Higher than the stock.", refused: true }],
      marks: [{ text: "1 hole not reached", title: "A hole.", help: "hole-not-reached" }],
      grooves: [{ key: "grooves-0", tone: "plain", text: "2 grooves" }],
      unreached: "missed",
    });
    expect(ids(groups).look).toEqual(["unread", "sits-tooHigh", "mark-1 hole not reached", "tied", "unreached", "writing", "tocut", "from-side", "sides-more", "grooves-0", "not-checked"]);
  });

  it("keep a line no rule knows, before the details", () => {
    expect(ids(of([line("some-new-key"), line("another", "quiet")]))).toEqual({ ...empty, other: ["some-new-key", "another"] });
  });

  it("are all empty for a card that says nothing", () => {
    expect(ids(cardGroups(none))).toEqual(empty);
    for (const state of ["notWorked", "calledOff", "stale"] as const) {
      expect(ids(cardGroups({ ...none, card: { state, text: "x", action: "y" } }))).toEqual(empty);
    }
    expect(ids(cardGroups({ ...none, card: { state: "failed", text: "x", title: "why", action: "y" } }))).toEqual(empty);
  });

  it("say a part that could not be checked under what needs a look, with the button where its file is missing", () => {
    const groups = cardGroups({ ...none, card: { state: "unchecked", text: "Not checked: STEP file missing", title: "Its file is missing.", bring: true } });
    expect(groups.look).toMatchObject([{ tone: "warn", title: "Its file is missing.", source: { of: "unchecked", bring: true } }]);
  });

  it("fold the quiet marks and where the part lies, never a warning", () => {
    const where = partWhereRows({ up: "+x", turn: 90, at: [25, 4.39], lift: 4.39 });
    const groups = of([], {
      where,
      marks: [
        { text: "Curves slightly simplified", title: "t", quiet: true, help: "curves-simplified", row: { label: "Curves simplified", value: "within 0.01 mm" } },
        { text: "2 lost", title: "t", help: "lost-shapes" },
      ],
    });
    expect(groups.details.map((r) => [r.help, r.label, r.value])).toEqual([
      ["way-up", "Right side up, turned 90°", undefined],
      ["position", "Position", "X 25, Y 4.39 mm"],
      ["height", "Off the bottom", "4.39 mm"],
      ["curves-simplified", "Curves simplified", "within 0.01 mm"],
    ]);
    expect(groups.look.map((r) => r.text)).toEqual(["2 lost"]);
  });

  it("say that every face is reached under the size, and that nothing differs", () => {
    expect(ids(of([line("none", "quiet")], { unreached: "reached" }))).toEqual({ ...empty, quiet: ["none", "unreached"] });
  });

  it("keep a side's name in each row of a list cut from two sides", () => {
    const groups = of([
      line("tocut", "plain", { row: { label: "Side 1 · To cut", value: "3 shapes" } }),
      line("tocut-side2", "plain", { row: { label: "Side 2 · To cut", value: "1 shape" } }),
      line("side1-left", "plain", { row: { label: "Side 1", value: "up to 0.4 mm" }, place: "deepest at X 1.0 Y 2.0 mm" }),
      line("side2-left", "plain", { row: { label: "Side 2", value: "up to 1.1 mm" } }),
    ]);
    expect(groups.look.map((r) => [r.label, r.value])).toEqual([["Side 1 · To cut", "3 shapes"], ["Side 2 · To cut", "1 shape"]]);
    expect(groups.left.map((r) => [r.label, r.value, r.place])).toEqual([["Side 1", "up to 0.4 mm", "deepest at X 1.0 Y 2.0 mm"], ["Side 2", "up to 1.1 mm", undefined]]);
  });

  it("show a line whole where it has no label and value of its own, and keep its words for the name and the tip", () => {
    const [row] = of([line("between", "check", { text: "Left between the sides: up to 1 mm", title: "Why." })]).look;
    expect(row).toMatchObject({ label: "Left between the sides: up to 1 mm", text: "Left between the sides: up to 1 mm", title: "Why." });
  });
});

describe("the sort of fact a line says", () => {
  it("is told by its key, or by the line itself", () => {
    const keys = ["loose", "side2-tied", "tocut-side3", "side1-drill-left", "sloped", "otherSteps", "held", "joined", "between-unsaid", "some-new-key"];
    expect(keys.map((key) => helpOf(line(key)))).toEqual(["cut-loose", "cut-into", "to-cut", "left-drill", "left-sloped", "other-steps", "held", "still-joined", "not-checked", "other"]);
    expect(helpOf(line("side2-left", "quiet"))).toBe("left-edge");
    expect(helpOf(line("drawnRound", "check"))).toBe("cut-into");
    expect(helpOf(line("drawnRound"))).toBe("cut-as-drawn");
    expect(helpOf(line("parted"))).toBe("cut-free");
    expect(helpOf(line("parted", "plain", { help: "held-neck" }))).toBe("held-neck");
  });
});

describe("how a turned part is held", () => {
  it("stands together: each end's parting off and the far stem", () => {
    expect(ids(of([line("parted"), line("parted-far"), line("farStem")])).holding).toEqual(["parted", "parted-far", "farStem"]);
  });
});
