import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { ShapeJudged, SideChecked } from "../core/types";
import { sideRows, stillJoinedRow, type Say } from "./between";
import type { CardRowData, HelpKind } from "./cardGroups";
import { cardTip, holeReason, type CardTip } from "./cardTips";
import { grooveLines } from "./grooves";
import { noteMarks } from "./notes";
import { heldOutlineRow, partWhereRows, type CardLine } from "./partCard";
import { shapeMarks, SIMPLIFIED, SLOPES_BEHIND } from "./partRow";

const row = (help: HelpKind, more: Partial<CardRowData> = {}): CardRowData => ({ id: help, help, tone: "plain", label: help, text: help, title: `The sentence of ${help}.`, source: { of: "state" }, ...more });
const tip = (help: HelpKind, more: Partial<CardRowData> = {}, axis = false): CardTip => cardTip(row(help, more), { axis })!;
const all = (t: CardTip) => [t.title, ...t.sentences, t.todo ?? "", ...t.small].join(" ");

/** Every kind of fact: a new one does not compile until it is said here whether it has a picture. */
const PICTURED: Record<HelpKind, boolean> = {
  writing: false,
  "file-unread": false,
  "part-not-checked": true,
  "higher-than-stock": true,
  "past-edge": true,
  "underside-not-cut": true,
  "cannot-lay-over": true,
  "lost-shapes": true,
  "holes-not-told-apart": false,
  "no-plain-edges": false,
  "no-slopes": false,
  slopes: true,
  "curves-simplified": true,
  "face-not-reached": true,
  "hole-not-reached": true,
  "hole-bottom-unknown": true,
  "uneven-bevel": true,
  "faces-set-aside": false,
  "faces-doubted": true,
  "core-notes": false,
  "unreached-faces": false,
  "every-face-reached": false,
  "cut-loose": true,
  "cut-into": true,
  overlap: true,
  "to-cut": true,
  "from-side": true,
  "more-sides": false,
  grooves: true,
  "bar-thread": true,
  "between-sides": true,
  "not-checked": true,
  "left-level": true,
  "left-sloped": true,
  "left-drill": true,
  "left-edge": true,
  "other-steps": true,
  "over-outline": true,
  held: true,
  "still-joined": true,
  "held-neck": true,
  "cut-free": true,
  "cut-as-drawn": true,
  "nothing-differs": false,
  "way-up": false,
  position: true,
  height: false,
  other: false,
};
const KINDS = Object.keys(PICTURED) as HelpKind[];

describe("the tip of a part's row", () => {
  it.each(KINDS)("is there for a row of %s with a sentence, short, with its picture where one explains", (help) => {
    const t = tip(help);
    expect(t.title).not.toBe("");
    expect(t.sentences.length).toBeLessThanOrEqual(3);
    expect(t.picture !== undefined).toBe(PICTURED[help]);
    expect(all(t)).not.toMatch(/\bwood/i);
  });

  it("is not there for a row with no sentence, but for the grooves no step cuts", () => {
    for (const help of KINDS) expect(cardTip(row(help, { title: undefined }), { axis: false }) !== null, help).toBe(help === "grooves" || help === "bar-thread");
  });

  it.each(KINDS.filter((help) => !["grooves", "bar-thread", "uneven-bevel", "curves-simplified", "position", "holes-not-told-apart", "no-plain-edges", "no-slopes", "left-level", "left-sloped", "left-drill", "left-edge", "other-steps", "held", "still-joined"].includes(help)))(
    "keeps the whole sentence of %s",
    (help) => {
      const t = tip(help);
      expect([...t.sentences, ...t.small]).toContain(`The sentence of ${help}.`);
    },
  );
});

describe("the tip of holes not reached", () => {
  const what = "A round hole 3 mm wide at (46, 7)";
  const sentences = {
    under: `${what} opens downward, under the part: it is not reached from above.`,
    closed: `${what} lies closed inside the part: it is not reached.`,
    covered: `${what} is covered above in part: it is not reached from above.`,
    slant: "A hole 3 mm wide at 30° to upright, near (46, 7): it is not cut from above.",
    other: `${what} is not cut from above.`,
  } as const;

  it.each(Object.entries(sentences))("tells the reason %s by the core's sentence, which it keeps", (reason, sentence) => {
    expect(holeReason(sentence)).toBe(reason);
    const t = tip("hole-not-reached", { title: sentence });
    expect(t.picture?.name).toBe(`hole-${reason}`);
    expect(t.small).toEqual([sentence]);
  });

  it("claims no reason where the sentence gives none, and says nothing to do", () => {
    const t = tip("hole-not-reached", { title: sentences.other });
    expect(t.todo).toBeUndefined();
    expect(all(tip("hole-not-reached", { title: sentences.other })).replace(sentences.other, "")).not.toMatch(/downward|closed|covered|slant/);
  });

  it("shows the most common reason of several, and lists each hole", () => {
    const list = [sentences.closed, sentences.under, sentences.under];
    const t = tip("hole-not-reached", { title: list.join("\n") });
    expect(t.title).toBe("3 holes are not reached");
    expect(t.sentences[0]).toContain("for 2 of them");
    expect(t.picture?.name).toBe("hole-under");
    expect(t.small).toEqual(list);
  });

  it("lists every hole, however many: each place is said nowhere else", () => {
    const list = Array.from({ length: 8 }, (_, i) => sentences.closed.replace("(46, 7)", `(${i}, 1)`));
    const t = tip("hole-not-reached", { title: list.join("\n") });
    expect(t.small).toEqual(list);
    expect(t.sentences[0]).toBe("All for the same reason.");
  });

  it("says what to do for each reason of several, not the most common one's for all", () => {
    const t = tip("hole-not-reached", { title: [sentences.closed, sentences.closed, sentences.under].join("\n") });
    expect(t.todo).toMatch(/^2 are closed all round: nothing by cutting\..* 1 opens underneath: add a Turn step/);
  });

  it("does not send a hole that opens out of a side to Rotate first", () => {
    expect(tip("hole-not-reached", { title: sentences.slant.replace("30°", "90°") }).todo).toMatch(/^if the hole opens straight out of a side.*Turn step/);
  });

  it("says to turn the bar, not the part, for a slant on the 4th axis", () => {
    expect(tip("hole-not-reached", { title: sentences.slant }, true).todo).toContain("4th axis");
    expect(tip("hole-not-reached", { title: sentences.slant }).todo).toContain("Rotate");
  });
});

describe("doubts and caveats", () => {
  const say: Say = { names: new Map(), quoted: (n) => `"${n}"`, unaccounted: () => null, toStep: () => undefined, toEnd: { to: "stock", at: 1, colours: false } };

  it("say that places may be cut through", () => {
    const joint = { kind: "other", at: [1, 2], thickest: 1, thinnest: 1, length: 5, perhapsCutThrough: true };
    const line = stillJoinedRow({ places: 2, tabs: 0, others: 2, list: [joint, joint], more: 0 } as never, say)!;
    expect(all(tip("still-joined", { title: line.title, figures: line.figures }))).toContain("may be cut through");
    expect(all(tip("between-sides", { figures: { perhaps: true } }))).toContain("may be cut through");
  });

  it("say a cut may be what was cut while the bar turned", () => {
    const t = tip("cut-into", { figures: { by: "perhaps", amount: "0.3 mm" } });
    expect(t.sentences.join(" ")).toContain("may be what was cut while the bar turned");
  });

  it("say that the layer is hidden", () => {
    const shapes = [{ shape: 0, kind: "outline", verdict: "inPart", wall: { places: 4 } }] as unknown as ShapeJudged[];
    const line = heldOutlineRow(shapes, { design: { regions: [{ id: 0, layer: 1 }], layers: [{ id: 1, hidden: true }] } } as never)!;
    const t = tip("held", { title: line.title, figures: line.figures });
    expect(t.small).toContain("The part's layer is hidden, so they cannot be lit.");
    expect(all(t)).toContain("4 places");
  });

  it("do not say to put a lifted part down where it is on the bar", () => {
    expect(tip("underside-not-cut").todo).toContain("Sit on the material's bottom");
    expect(tip("underside-not-cut", {}, true).todo).toContain("Turn step");
  });

  it("say to lower a part that is too high only for being lifted, and not to buy thicker material", () => {
    const lifted = tip("higher-than-stock", { figures: { fitsLowered: true } });
    expect(lifted.todo).toContain("Sit on the material's bottom");
    expect(all(lifted)).not.toContain("thicker");
    expect(tip("higher-than-stock", { figures: { fitsLowered: true } }, true).todo).toBe("lower the part, under Edit.");
    expect(tip("higher-than-stock").todo).toContain("thicker");
    expect(lifted.picture?.name).toBe("too-high-lifted");
    const unlaid = tip("cannot-lay-over", { figures: { fitsLowered: true } });
    expect(unlaid.todo).toBe(lifted.todo);
    expect(all(unlaid)).not.toContain("thicker");
  });

  it("say of one clean side only that side", () => {
    expect(tip("nothing-differs", { id: "line-side2-clean", text: "Side 2 · As the part has it" }).title).toBe("Side 2 · As the part has it");
    expect(tip("nothing-differs", { id: "line-none" }).title).toBe("Nothing differs from your part");
  });

  it("do not tell a step that may have tabs to add them", () => {
    expect(tip("cut-loose", { figures: { tabs: true } }).todo).toContain("check that this step leaves tabs");
  });

  it("say that Finish to the model is not built on the 4th axis, and name it on the bed", () => {
    expect(tip("left-sloped").todo).toContain("Finish to the model");
    expect(tip("left-sloped", {}, true).todo).toBeUndefined();
    expect(tip("left-sloped", {}, true).sentences.join(" ")).not.toContain("Finish");
    expect(tip("left-sloped", {}, true).small.join(" ")).toContain("not built yet");
  });
});

describe("no number and no place of a sentence is lost where the words are new", () => {
  const found = (most: number) => ({ most, at: [31.2, 8], area: 210 });
  const say: Say = { names: new Map(), quoted: (n) => `"${n}"`, unaccounted: () => null, toStep: () => undefined, toEnd: { to: "stock", at: 1, colours: false } };
  const side = { side: 2, face: "front", sideName: "the front edge", end: { left: found(1.4), leftSloped: found(0.7), cutInto: null }, places: null } as unknown as SideChecked;
  const lines: CardLine[] = [...sideRows([side], say).facts, ...sideRows([side], say, undefined, { outlineNotCut: true, drilled: () => [] }).facts];

  it.each(lines.map((line) => [`${line.key} ${line.tone}`, line] as const))("in %s", (_name, line) => {
    const help: HelpKind = line.key.endsWith("sloped") ? "left-sloped" : line.tone === "quiet" ? "left-edge" : "left-level";
    const said = all(tip(help, { title: line.title, place: line.place, figures: line.figures, text: line.text }));
    for (const number of line.title!.match(/\d+(\.\d+)?/g)!) expect(said, number).toContain(number);
    expect(said).toContain("Side 2");
  });
});

describe("the tips of the facts that are no line of the card", () => {
  it("name the groove's count and where it runs", () => {
    const groove = { alike: 0, at: [0, 0, 0], from: 0.8, to: 100, depth: 1, width: 3 };
    const project = { id: "p", design: { models: [{ id: 1 }] }, steps: [{ id: "g", task: { type: "grooves", model: 1, picked: [] } }] };
    const [line] = grooveLines(project as never, 1, { grooves: [groove, groove], cannot: [], threads: [] } as never, null);
    const t = cardTip(row("grooves", { title: undefined, figures: line.figures }), { axis: true })!;
    expect(all(t)).toContain("2 grooves");
    expect(t.small).toEqual(["From 0.8 to 100 mm, measured along the bar from your part's end by the chuck."]);
    expect(t.picture?.figures).toMatchObject({ count: 2, from: "0.8", to: "100" });
  });

  it("are made from the marks as the card makes them", () => {
    const notes = ["The part's faces could not be read.", "Something new of the part."];
    for (const mark of [...noteMarks(notes), SIMPLIFIED, SLOPES_BEHIND, ...shapeMarks({ regions: [], layers: [], models: [{ id: 1 }] } as never, { id: 1 }, undefined, false, "Too high to lay over.")]) {
      expect(cardTip(row(mark.help!, { title: mark.title }), { axis: false }), mark.help).not.toBeNull();
    }
  });

  it("say where the part lies", () => {
    const position = partWhereRows({ up: "top", turn: 0, at: [25, 4.39], lift: 0 } as never).find((w) => w.help === "position")!;
    const t = tip("position", { title: position.title, figures: position.figures });
    expect(t.picture?.figures).toMatchObject({ x: "25", y: "4.39" });
    expect(all(t)).toContain("Edit");
  });
});

