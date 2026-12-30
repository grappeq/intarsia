import { describe, expect, it } from "vitest";
import type { Design, Feature } from "../core/types";
import type { Card } from "./partCard";
import type { PlacedModel, Project, PartChecked, StockTimeline } from "../core/types";
import { cardOf } from "./partCard";
import {
  ASK_LASTS,
  aloneSelected,
  createPartAsk,
  foldSaid,
  menuButtonKey,
  nameDoes,
  openKept,
  openOnSelect,
  partCount,
  partsSaid,
  partWarnings,
  scrollWithin,
  shapeMarks,
  simplifiedMarks,
  stockSaid,
  toggled,
  unlayeredParts,
  unwrittenTitle,
  warningWords,
  type PartLooks,
  type PartSays,
} from "./partRow";
import { PLAIN_BEHIND } from "./notes";

const ring = [
  [0, 0],
  [10, 0],
  [10, 10],
  [0, 10],
] as [number, number][];
const feature = (key: string, extra: Partial<Feature> = {}): Feature => ({ model: 1, key, kind: "area", floor: 5, ...extra });
/** A drawing with part 1's shapes on a layer of its own: an area, and those given. */
function design(extra: { feature: Feature }[] = [], layered = true): Design {
  const regions = [{ feature: feature("a") }, ...extra].map((one, id) => ({ id, outer: ring, holes: [], ...one }));
  return { width: 100, height: 100, scale: 1, mirror: false, regions, layers: layered ? [{ id: 0, name: "Layer 1" }, { id: 1, name: "Block", locked: true, model: 1 }] : undefined, models: [{ id: 1 }] } as unknown as Design;
}
const plainEdge = feature("plain", { kind: "edge", floor: 9, top: 9, edge: { side: "inside", width: 0 } });

describe("the marks of a part's shapes, in its opened row", () => {
  it("are none for a part with nothing to say", () => {
    expect(shapeMarks(design(), { id: 1 }, undefined)).toEqual([]);
    expect(shapeMarks(design(), { id: 1 }, { notes: [], holes: [], plain: [] })).toEqual([]);
  });

  it("say how many of its shapes are lost, a plain edge among them", () => {
    const lost = design([{ feature: feature("b", { lost: true }) }, { feature: { ...plainEdge, lost: true } }]);
    expect(shapeMarks(lost, { id: 1 }, undefined)).toEqual([{ text: "2 lost", title: "Not in the part as it stands now, and used by a step: cut by nothing", help: "lost-shapes", figures: { count: 2 } }]);
  });

  it("count a lost shape of the underside among those lost", () => {
    const lost = design([{ feature: feature("b", { lost: true }) }, { feature: feature("bottom:b", { lost: true }) }]);
    expect(shapeMarks(lost, { id: 1 }, undefined)[0].text).toBe("2 lost");
  });

  it("say that a part cannot be laid over, in the core's words, where it is told so", () => {
    const words = "\"Block\" stands higher than the material is thick, so it cannot be laid on its other face.";
    expect(shapeMarks(design(), { id: 1 }, undefined, true, words)).toEqual([{ text: "Cannot be laid over", title: words, help: "cannot-lay-over" }]);
    expect(shapeMarks(design(), { id: 1 }, undefined, true)).toEqual([]);
  });

  it("say the shapes are behind where the core finds holes or plain edges the drawing does not have", () => {
    const noted = { notes: [], holes: ["hole:through"], plain: ["plain"] };
    expect(shapeMarks(design(), { id: 1 }, noted).map((m) => m.text)).toEqual(["Holes not told apart", PLAIN_BEHIND.text]);
    // A part whose shapes were never written has no layer, and is not behind: nothing is written by itself.
    expect(shapeMarks(design([], false), { id: 1 }, noted)).toEqual([]);
  });

  it("say what the core found that is no shape", () => {
    const noted = { notes: ["A round hole 4 mm wide at (35.5, 20) opens downward, under the part: it is not reached from above."], holes: [] };
    expect(shapeMarks(design(), { id: 1 }, noted).map((m) => m.text)).toEqual(["1 hole not reached"]);
  });

  it("say the lost shapes first, then what the core found", () => {
    const noted = { notes: ["A round hole 4 mm wide at (35.5, 20) opens downward, under the part: it is not reached from above."], holes: ["hole:through"] };
    expect(shapeMarks(design([{ feature: feature("b", { lost: true }) }]), { id: 1 }, noted).map((m) => m.text)).toEqual(["1 lost", "Holes not told apart", "1 hole not reached"]);
  });
});

describe("the warnings of a part's row", () => {
  const checked = (tones: ("check" | "plain" | "quiet")[]): Card => ({ state: "checked", lines: tones.map((tone, i) => ({ key: `${i}`, text: `${i}`, tone })) });
  const says = (change: Partial<PartSays> = {}): PartSays => ({ marks: [], checks: 0, unread: "", card: { state: "nothing" }, ...change });

  it("are none where there is nothing to mend", () => {
    expect(partWarnings(says())).toBe(0);
    expect(partWarnings(says({ card: checked(["plain", "quiet"]) }))).toBe(0);
  });

  it("count each mark, each thing said of how it sits, its file not read, each row marked ▲ and a part not checked", () => {
    expect(partWarnings(says({ marks: [{ text: "2 lost", title: "" }], checks: 2, unread: "STEP file missing", card: checked(["check", "plain", "check"]) }))).toBe(6);
    expect(partWarnings(says({ card: { state: "unchecked", text: "Not checked", title: "", bring: false } }))).toBe(1);
  });

  it("count a part not checked once, its file not read being the same thing", () => {
    expect(partWarnings(says({ unread: "STEP file missing", card: { state: "unchecked", text: "Not checked: STEP file missing", title: "", bring: true } }))).toBe(1);
  });

  it("do not count the state of the stock, which the foot of the list says once", () => {
    for (const card of [
      { state: "notWorked", text: "", action: "" },
      { state: "calledOff", text: "", action: "" },
      { state: "stale", text: "", action: "" },
      { state: "failed", text: "", title: "", action: "" },
    ] as Card[]) {
      expect(partWarnings(says({ card }))).toBe(0);
    }
  });

  it("are named by how many", () => {
    expect(warningWords(1)).toBe("1 warning");
    expect(warningWords(3)).toBe("3 warnings");
  });

  it("are added up for the folded list, the sum of the rows' own, with the stock that could not be worked out", () => {
    const failed = stockSaid({ state: "failed", text: "The stock could not be worked out", title: "No tool", action: "Try again" });
    const stale = stockSaid({ state: "stale", text: "The project has changed since the stock was worked out", action: "Work it out again" });
    expect(foldSaid([], null)).toEqual({ count: 0, words: "" });
    // Two parts, of 3 and 1: four warnings, not two.
    expect(foldSaid([{ warnings: 3 }, { warnings: 0 }, { warnings: 1 }], null)).toEqual({ count: 4, words: "4 warnings on 2 parts" });
    expect(foldSaid([{ warnings: 1 }], null)).toEqual({ count: 1, words: "1 warning on 1 part" });
    expect(foldSaid([{ warnings: 0 }], failed)).toEqual({ count: 1, words: "The stock could not be worked out" });
    expect(foldSaid([{ warnings: 2 }], failed)).toEqual({ count: 3, words: "2 warnings on 1 part, and the stock could not be worked out" });
    expect(foldSaid([{ warnings: 0 }], stale).count).toBe(0);
  });
});

describe("the state of the stock, at the foot of the list", () => {
  it("is said in a few words, with the sentence behind them and the card's button", () => {
    expect(stockSaid({ state: "notWorked", text: "The stock is not worked out yet", action: "Work it out" })).toEqual({
      text: "Stock not worked out",
      title: "The stock is not worked out yet: the parts are held against it once it is.",
      action: "Work it out",
      warn: false,
    });
    expect(stockSaid({ state: "calledOff", text: "Cancelled: the stock is not worked out", action: "Work it out" })).toEqual({ text: "Working out cancelled", title: "Cancelled: the stock is not worked out", action: "Work it out", warn: false });
    expect(stockSaid({ state: "stale", text: "The project has changed since the stock was worked out", action: "Work it out again" })).toMatchObject({ text: "Stock out of date", action: "Work it out again", warn: false });
  });

  it("is a warning, with the error behind it, where it could not be worked out", () => {
    expect(stockSaid({ state: "failed", text: "The stock could not be worked out", title: "No tool for Pocket", action: "Try again" })).toEqual({
      text: "Working out failed",
      title: "The stock could not be worked out: No tool for Pocket",
      action: "Try again",
      warn: true,
    });
  });

  it("is nothing where each part has its own verdict, or there is nothing to say", () => {
    expect(stockSaid({ state: "nothing" })).toBeNull();
    expect(stockSaid({ state: "checked", lines: [] })).toBeNull();
    expect(stockSaid({ state: "unchecked", text: "Not checked", title: "", bring: true })).toBeNull();
  });
});

describe("which parts' rows are open", () => {
  it("takes the part selected alone, while the drawing is edited", () => {
    expect(aloneSelected(true, [4])).toBe(4);
    expect(aloneSelected(true, [4, 5])).toBeNull();
    expect(aloneSelected(true, [])).toBeNull();
    expect(aloneSelected(false, [4])).toBeNull();
  });

  it("opens a part's row once it comes to be the one selected, and leaves the others as they were", () => {
    const open = new Set([2]);
    expect([...openOnSelect(open, 3, null)]).toEqual([2, 3]);
    expect([...openOnSelect(open, 3, 1)]).toEqual([2, 3]);
    // Nothing selected alone, or the same part still: nothing changes, and nothing closes.
    expect(openOnSelect(open, null, 2)).toBe(open);
    expect(openOnSelect(open, 2, null)).toBe(open);
  });

  it("keeps a row closed by hand closed while the same part stays selected", () => {
    const shut = toggled(new Set([3]), 3);
    expect(shut.has(3)).toBe(false);
    expect(openOnSelect(shut, 3, 3).has(3)).toBe(false);
  });

  it("opens and closes a row by its chevron, several at once", () => {
    const one = toggled(new Set(), 1);
    const two = toggled(one, 2);
    expect([...two]).toEqual([1, 2]);
    expect([...toggled(two, 1)]).toEqual([2]);
    expect(one.has(2)).toBe(false);
  });

  it("forgets the rows of parts that are gone", () => {
    const open = new Set([1, 2]);
    expect(openKept(open, [{ id: 1 }, { id: 2 }])).toBe(open);
    expect([...openKept(open, [{ id: 2 }])]).toEqual([2]);
    expect(openKept(open, []).size).toBe(0);
  });
});

describe("the part another view asks the layers to show", () => {
  const all = () => true;

  it("is taken once, and told to whoever listens", () => {
    const ask = createPartAsk();
    let heard = 0;
    const stop = ask.hear(() => heard++);
    expect(ask.take(all, 0)).toBeNull();
    const before = ask.looks();
    ask.ask(7, 0);
    expect([heard, ask.looks() > before]).toEqual([1, true]);
    expect(ask.take(all, 10)).toBe(7);
    expect(ask.take(all, 10)).toBeNull();
    stop();
    ask.ask(8, 0);
    expect(heard).toBe(1);
    // Kept for a list drawn just after, as when the drawing is shown again.
    expect(ask.take(all, 100)).toBe(8);
  });

  it("is dropped when its part is gone, so that a part brought back by undo does not open by it", () => {
    const ask = createPartAsk();
    ask.ask(7, 0);
    expect(ask.take((id) => id !== 7, 1)).toBeNull();
    // And not kept for later.
    expect(ask.take(all, 2)).toBeNull();
  });

  it("does not wait: no list took it soon after, it is dropped", () => {
    const ask = createPartAsk();
    ask.ask(7, 1000);
    expect(ask.take(all, 1000 + ASK_LASTS + 1)).toBeNull();
    ask.ask(7, 1000);
    expect(ask.take(all, 1000 + ASK_LASTS)).toBe(7);
  });

  it("tells every hearer, but not one taken away while the others are told", () => {
    const ask = createPartAsk();
    const told: string[] = [];
    let stopB = () => {};
    const stopA = ask.hear(() => {
      told.push("a");
      stopB();
    });
    stopB = ask.hear(() => told.push("b"));
    ask.ask(1, 0);
    expect(told).toEqual(["a"]);
    // One that takes itself away is told this once.
    const stopC = ask.hear(() => {
      told.push("c");
      stopC();
    });
    ask.ask(2, 0);
    ask.ask(3, 0);
    expect(told).toEqual(["a", "a", "c", "a"]);
    stopA();
  });
});

describe("the parts as the list says them", () => {
  const model = (id: number) => ({ id, name: `part${id}`, fingerprint: "f", up: "+z", at: [id, 0], size: [10, 10, 3] }) as PlacedModel;
  const placed = (models: PlacedModel[]) => ({ ...design(), models }) as Design;
  const project = (d: Design) => ({ id: "p", name: "P", design: d, steps: [{ id: "a", name: "Pocket" }] }) as unknown as Project;
  const looks = (change: Partial<PartLooks> = {}): PartLooks => ({ noted: () => undefined, sits: () => [], unread: () => "", writing: () => false, read: () => undefined, ...change });

  it("give the stock's state once, the same for every part, whatever part is first", () => {
    const one = model(1);
    const two = model(2);
    const d = placed([one, two]);
    const p = project(d);
    const states: [ReturnType<typeof cardOf>["state"], Parameters<typeof cardOf>[0], boolean][] = [
      ["notWorked", null, false],
      ["calledOff", null, true],
      ["failed", { project: p, result: null, errors: ["No tool"] }, false],
      ["stale", { project: { ...p }, result: { steps: [], models: [] } as unknown as StockTimeline }, false],
    ];
    for (const [state, timeline, calledOff] of states) {
      const a = cardOf(timeline, p, one, calledOff);
      const b = cardOf(timeline, p, two, calledOff);
      expect(a.state).toBe(state);
      expect(b).toEqual(a);
      const said = partsSaid(timeline, p, d, calledOff, looks());
      expect(said.stock).toEqual(stockSaid(a));
      expect([...said.said.values()].every((s) => s.warnings === 0)).toBe(true);
    }
  });

  it("say of a part that cannot be laid on its other face, while a turn counts, that it cannot, in the core's words", () => {
    const tall = { ...model(1), size: [10, 10, 15] } as PlacedModel;
    const d = placed([tall, model(2)]);
    const turned = { ...project(d), base: { thickness: 12 }, steps: [{ id: "t", name: "Turn", task: { type: "turn", about: "y", angle: 180 } }] } as unknown as Project;
    const said = partsSaid(null, turned, d, false, looks());
    expect(said.said.get(1)!.marks).toEqual([{ text: "Cannot be laid over", title: "\"part1\" stands higher than the material is thick, so it cannot be laid on its other face.", help: "cannot-lay-over" }]);
    expect(said.said.get(2)!.marks).toEqual([]);
    // No turn that counts: it is not said.
    expect(partsSaid(null, { ...turned, steps: [] }, d, false, looks()).said.get(1)!.marks).toEqual([]);
  });

  it("give each part what is read of it, its file not read dropped where it could not be checked", () => {
    const one = model(1);
    const two = model(2);
    const d = placed([one, two]);
    const p = project(d);
    const checked = (m: number, unchecked: string | null): PartChecked =>
      ({ model: m, name: "", unchecked, why: unchecked ? "notHere" : null, cells: 1, end: { left: null, leftSloped: null, cutInto: null }, tied: null, drawn: null }) as PartChecked;
    const timeline = { project: p, result: { steps: [{ stepId: "a" }], models: [checked(1, null), checked(2, "Its file is missing")], smallest: 0.05, snapshots: [] } as unknown as StockTimeline };
    const sits = [{ model: 1, kind: "tooHigh", text: "Higher", refused: false }] as never;
    const said = partsSaid(timeline, p, d, false, looks({ unread: () => "STEP file missing", sits: (m) => (m.id === 1 ? sits : []), writing: (m) => m.id === 2 }));
    expect(said.stock).toBeNull();
    expect(said.said.get(1)).toMatchObject({ unread: "STEP file missing", checks: 1, writing: false, warnings: 2 });
    expect(said.said.get(2)).toMatchObject({ unread: "", checks: 0, writing: true, warnings: 1 });
    expect(said.fold).toEqual({ count: 3, words: "3 warnings on 2 parts" });
  });

  it("say quietly, and as no warning, that a part's curves were simplified, of the body that was read coarser alone", () => {
    const d = placed([{ ...model(1), body: 1 }, { ...model(2), body: 0 }]);
    const read = () => ({ coarser: [{ body: 1, angle: 0.15 }] });
    const said = partsSaid(null, project(d), d, false, looks({ read }));
    expect(said.said.get(1)!.marks).toEqual([
      {
        help: "curves-simplified",
        row: { label: "Curves simplified", value: "within 0.01 mm" },
        text: "Curves slightly simplified",
        title: "This part is more detailed than the app can work with, so its curves were simplified a little. They are still within 0.01 mm of your file.",
        quiet: true,
      },
    ]);
    expect(said.said.get(2)!.marks).toEqual([]);
    expect(said.said.get(1)!.warnings).toBe(0);
    expect(said.fold).toEqual({ count: 0, words: "" });
  });

  it("say it of a part placed as the whole file where any body of it was read coarser, after its other marks", () => {
    const tall = { ...model(1), size: [10, 10, 15] } as PlacedModel;
    const d = placed([tall]);
    const turned = { ...project(d), base: { thickness: 12 }, steps: [{ id: "t", name: "Turn", task: { type: "turn", about: "y", angle: 180 } }] } as unknown as Project;
    const before = partsSaid(null, turned, d, false, looks()).said.get(1)!;
    const fine = partsSaid(null, turned, d, false, looks({ read: () => ({}) })).said.get(1)!;
    const coarse = partsSaid(null, turned, d, false, looks({ read: () => ({ coarser: [{ body: 2, angle: 0.15 }] }) })).said.get(1)!;
    expect(fine).toEqual(before);
    expect(coarse.marks.map((m) => m.text)).toEqual(["Cannot be laid over", "Curves slightly simplified"]);
    expect(coarse.warnings).toBe(before.warnings);
  });

  it("say nothing of simplified curves while a part's file is not read", () => {
    expect(simplifiedMarks(model(1), undefined)).toEqual([]);
  });

  it("say nothing of the stock where there are no parts", () => {
    const d = placed([]);
    expect(partsSaid(null, project(d), d, false, looks())).toEqual({ said: new Map(), stock: null, fold: { count: 0, words: "" } });
  });

  it("tell the parts whose shapes were never written: they have no layer", () => {
    const d = { ...design(), models: [model(1), model(2)] } as Design;
    expect(unlayeredParts(d).map((m) => m.id)).toEqual([2]);
    expect(unlayeredParts({ ...d, models: undefined })).toEqual([]);
  });
});

describe("a click on a part's name", () => {
  it("selects it while the drawing is edited, edits the drawing with it selected with no step open, and does nothing with one open", () => {
    expect(nameDoes(true, null)).toBe("select");
    expect(nameDoes(true, "s")).toBe("select");
    expect(nameDoes(false, null)).toBe("edit");
    expect(nameDoes(false, "s")).toBe("none");
  });

  it("is said where the shapes of a part that has none are written, true from wherever the page stands", () => {
    expect(unwrittenTitle("select")).toBe("Its shapes are not written yet: click its name to select it alone, then Its file ▾, Write the shapes, above the drawing");
    expect(unwrittenTitle("edit")).toBe("Its shapes are not written yet: click its name to edit the drawing with it selected, then Its file ▾, Write the shapes, above the drawing");
    expect(unwrittenTitle("none")).toBe("Its shapes are not written yet: under Edit, with the part alone selected, Its file ▾, Write the shapes, above the drawing");
  });
});

describe("the count on a part's row", () => {
  it("is the number of its shapes, or says they are being written, in the same place", () => {
    expect(partCount(3, false)).toEqual({ text: "3", words: "3 shapes" });
    expect(partCount(1, false)).toEqual({ text: "1", words: "1 shape" });
    expect(partCount(3, true)).toEqual({ text: "…", words: "Writing shapes…" });
  });
});

describe("a row brought into view in the list", () => {
  const frame = { top: 100, bottom: 300 };
  it("is left where it is when all of it is in view", () => {
    expect(scrollWithin({ top: 120, bottom: 200 }, frame, 40)).toBeNull();
  });
  it("is scrolled up to, or down to, by as little as it takes", () => {
    expect(scrollWithin({ top: 80, bottom: 150 }, frame, 40)).toBe(20);
    expect(scrollWithin({ top: 250, bottom: 340 }, frame, 40)).toBe(80);
  });
  it("is shown from its top where it is taller than the frame", () => {
    expect(scrollWithin({ top: 250, bottom: 600 }, frame, 40)).toBe(190);
  });
});

describe("the heading's + while its menu is open", () => {
  it("sends the down and up arrows into the menu and keeps the others from the drawing", () => {
    expect(menuButtonKey("ArrowDown", true)).toBe("first");
    expect(menuButtonKey("ArrowUp", true)).toBe("last");
    expect(menuButtonKey("ArrowLeft", true)).toBe("keep");
    expect(menuButtonKey("ArrowRight", true)).toBe("keep");
    expect(menuButtonKey("Enter", true)).toBeNull();
    expect(menuButtonKey("ArrowDown", false)).toBeNull();
  });
});
