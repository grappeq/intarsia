import { describe, expect, it } from "vitest";
import type { Step, StepSide } from "../core/types";
import { defaultInlay, duplicateStep, fileNumbers, isByHand, isInlayBound, isSuppressed, missingFor, newStep, stepSummary, stepToolIds, withSuppressed, withoutOrphans, withoutStep, STEP_LABELS, DEFAULT_SETUP } from "./model";
import { DEFAULT_ORIGIN } from "./origin";
import { aboutLetter, aboutWords, canDuplicate, depthsAfterTurn, drawnFromNote, isTurn, lieWords, sideHeadings, sideOf, sidesKey, tailHeading, turnDrawn, turnEdges, turnFacts, turnSaid, turnSentence, turnStep, turnStepFor, turnStepOf, turnedAbout } from "./turn";
import { ARROW_MOVES, FIRST_LIE, moved } from "../model/lie";

const pocket = (id: string): Step => ({ ...newStep("pocket", [0], [], DEFAULT_SETUP), id, name: id });
const turn = (id: string, about: "x" | "y" = "y", suppressed = false): Step => ({ ...turnStep([]), id, name: id, task: { type: "turn", about, angle: 180 }, ...(suppressed ? { suppressed } : {}) });
const side = (stepId: string, n: number, stretch: number, lie: string | null = null, extra: Partial<StepSide> = {}): StepSide => ({
  stepId,
  side: n,
  sideName: `side ${n}`,
  face: n % 2 === 1 ? "top" : "bottom",
  stretch,
  lie,
  rotation: [],
  ...extra,
});

describe("a turn as a step", () => {
  it("is made about Y, with no shapes, and named by what is free", () => {
    const first = turnStep([]);
    expect(first.name).toBe("Turn over");
    expect(first.task).toEqual({ type: "turn", about: "y", angle: 180 });
    expect(first.regionIds).toEqual([]);
    expect(turnStep([first]).name).toBe("Turn over 2");
    expect(turnStep([first, { ...first, name: "Turn over 2" }], "x").task).toMatchObject({ about: "x" });
  });

  it("is by hand, of no inlay, and has no file, no tool and nothing missing", () => {
    const step = turn("t");
    expect(isTurn(step.task)).toBe(true);
    expect(isByHand(step.task)).toBe(true);
    expect(isInlayBound(step.task)).toBe(false);
    expect(isTurn(pocket("p").task)).toBe(false);
    expect(stepToolIds(step)).toEqual([]);
    expect(missingFor(step)).toBeNull();
    expect(stepSummary(step)).toBe("By hand, about Y");
    expect(stepSummary(turn("x", "x"))).toBe("By hand, about X");
    expect(STEP_LABELS.turn).toBe("Turn over");
    expect(defaultInlay("turn")).toEqual({ type: "turn", about: "y", angle: 180 });
  });

  it("can be suppressed, copied and deleted on its own, and goes with no inlay", () => {
    const steps = [pocket("p"), turn("t"), pocket("q")];
    expect(withoutOrphans(steps)).toBe(steps);
    expect(withoutStep(steps, "p").map((s) => s.id)).toEqual(["t", "q"]);
    expect(withoutStep(steps, "t").map((s) => s.id)).toEqual(["p", "q"]);
    const off = withSuppressed(steps, "t", true);
    expect(isSuppressed(off[1], off)).toBe(true);
    expect(isSuppressed(steps[1], steps)).toBe(false);
    const copy = duplicateStep(steps[1], steps)!;
    expect(copy).not.toBeNull();
    expect(copy.id).not.toBe("t");
    expect(copy.name).not.toBe("t");
    expect(copy.task).toEqual(steps[1].task);
  });

  it("is a step that ends a file, as the core counts: no number of its own, the next file after it", () => {
    expect(fileNumbers([pocket("a"), turn("t"), pocket("b")])).toEqual([1, null, 2]);
    // One that is suppressed ends nothing.
    expect(fileNumbers([pocket("a"), turn("t", "y", true), pocket("b")])).toEqual([1, null, 1]);
  });

  it("is turned about the other line without changing anything else", () => {
    const step = turn("t");
    const x = turnedAbout(step, "x");
    expect(x.task).toEqual({ type: "turn", about: "x", angle: 180 });
    expect(x.id).toBe("t");
    const other = pocket("p");
    expect(turnedAbout(other, "x")).toBe(other);
  });
});

describe("the words of a turn", () => {
  it("says which edges swap", () => {
    expect(turnEdges("y")).toEqual({ from: "left", to: "right" });
    expect(turnEdges("x")).toEqual({ from: "back", to: "front" });
  });

  it("uses the core's sentence for the first turn, and its own where that cannot be taken", () => {
    const first = side("t", 2, 1, "turned over about Y: the left edge is now on the right");
    expect(turnSentence("y", first)).toBe("Turned over about Y: the left edge is now on the right.");
    expect(turnSentence("y", undefined)).toBe("Turned over about Y: the left edge is now on the right.");
    expect(turnSentence("x", undefined)).toBe("Turned over about X: the back edge is now at the front.");
    // The turn is changed and the core has not said yet: its words are of the other line.
    expect(turnSentence("x", first)).toBe("Turned over about X: the back edge is now at the front.");
    // A later turn's lie says what all the turns do together.
    expect(turnSentence("x", side("t2", 3, 2, "turned over about X and Y: something"))).toBe("Turned over about X: the back edge is now at the front.");
  });

  it("lists the facts, and the depths only where Z0 is on the top face", () => {
    expect(turnFacts(DEFAULT_ORIGIN, 12).map((f) => f.label)).toEqual(["Done", "Origin after it", "Depths after it"]);
    expect(turnFacts(DEFAULT_ORIGIN, 12)[1].text).toBe("bottom left, top face, on the material as it then lies");
    expect(turnFacts(DEFAULT_ORIGIN, 12)[2].text).toBe("count on the material being 12 mm thick");
    const bed = { ...DEFAULT_ORIGIN, z: "bed" as const };
    expect(depthsAfterTurn(bed, 12)).toBeNull();
    expect(turnFacts(bed, 12).map((f) => f.label)).toEqual(["Done", "Origin after it"]);
  });

  it("says how a side lies in a few words", () => {
    expect(lieWords(null)).toBe("as laid down");
    expect(lieWords("turned over about Y: the left edge is now on the right")).toBe("turned over about Y");
    expect(lieWords("")).toBe("as laid down");
  });
});

describe("the sides in the list", () => {
  const list = [pocket("a"), pocket("b"), turn("t"), pocket("c")];
  const sides = [side("a", 1, 0), side("b", 1, 0), side("t", 2, 1, "turned over about Y: the left edge is now on the right", { turn: "turned over about Y" }), side("c", 2, 1, "turned over about Y: the left edge is now on the right")];

  it("asks the core only for a list that has a turn, and again only when the steps' turns change", () => {
    expect(sidesKey([pocket("a"), pocket("b")])).toBe("");
    const key = sidesKey(list);
    expect(key).not.toBe("");
    expect(sidesKey(list.map((s) => ({ ...s, name: "renamed" })))).toBe(key);
    expect(sidesKey([list[0], list[2], list[1], list[3]])).not.toBe(key);
    expect(sidesKey(list.map((s) => (s.id === "t" ? turnedAbout(s, "x") : s)))).not.toBe(key);
    expect(sidesKey(list.map((s) => (s.id === "t" ? { ...s, suppressed: true } : s)))).not.toBe(key);
  });

  it("puts a heading over each stretch, the turn staying in the side it ends", () => {
    const heads = sideHeadings(list, sides, "bottom left, top face");
    expect(heads.map((h) => h?.name ?? null)).toEqual(["Side 1", null, null, "Side 2"]);
    expect(heads[0]).toEqual({ side: 1, name: "Side 1", lie: "as laid down", origin: "bottom left, top face" });
    expect(heads[3]).toMatchObject({ lie: "turned over about Y" });
  });

  it("numbers by the turns that count: side 3 after a second turn, though the face is up again", () => {
    const steps = [pocket("a"), turn("t1"), pocket("b"), turn("t2"), pocket("c")];
    const said = [side("a", 1, 0), side("t1", 2, 1, "turned over about Y: x"), side("b", 2, 1, "turned over about Y: x"), side("t2", 3, 2, null), side("c", 3, 2, null)];
    expect(sideHeadings(steps, said, "o").map((h) => h?.name ?? null)).toEqual(["Side 1", null, "Side 2", null, "Side 3"]);
    expect(sideHeadings(steps, said, "o")[4]!.lie).toBe("as laid down");
  });

  it("shows none for a list with no turn that counts, or before the core has said", () => {
    expect(sideHeadings([pocket("a"), pocket("b")], [], "o")).toEqual([null, null]);
    const off = list.map((s) => (s.id === "t" ? { ...s, suppressed: true } : s));
    const none = [side("a", 1, 0), side("b", 1, 0), side("t", 1, 0), side("c", 1, 0)];
    expect(sideHeadings(off, none, "o").every((h) => h === null)).toBe(true);
    expect(sideHeadings(list, [], "o").every((h) => h === null)).toBe(true);
  });

  it("takes a step the core has not met yet to lie as the one above it", () => {
    const added = [...list, pocket("d")];
    expect(sideHeadings(added, sides, "o").map((h) => h?.name ?? null)).toEqual(["Side 1", null, null, "Side 2", null]);
  });

  it("starts with a heading of side 1 even when the list begins with a turn", () => {
    const steps = [turn("t"), pocket("a")];
    const said = [side("t", 2, 1, "turned over about Y: x"), side("a", 2, 1, "turned over about Y: x")];
    const heads = sideHeadings(steps, said, "o");
    expect(heads[0]).toMatchObject({ name: "Side 1", lie: "as laid down" });
    expect(heads[1]).toMatchObject({ name: "Side 2", lie: "turned over about Y" });
  });

  it("finds the side of a step, 1 where nothing is said, and says the one line over the drawing for another side", () => {
    expect(sideOf(sides, "c")).toBe(2);
    expect(sideOf(sides, "nobody")).toBe(1);
    expect(sideOf([], "a")).toBe(1);
    expect(drawnFromNote(1)).toBeNull();
    expect(drawnFromNote(2)).toBe("Drawn as seen from side 1. This step cuts from side 2.");
    expect(drawnFromNote(3)).toBe("Drawn as seen from side 1. This step cuts from side 3.");
  });
});

describe("the picture of a turn", () => {
  it("marks the left edge before and the right edge after a turn about Y, a line down the middle", () => {
    const d = turnDrawn("y", 120, 60);
    expect(d.before.mark.x1).toBe(d.before.x);
    expect(d.before.mark.x2).toBe(d.before.x);
    expect(d.after.mark.x1).toBe(d.after.x + d.after.w);
    expect(d.after.mark.y1).toBeLessThan(d.after.mark.y2);
    expect(d.axis.letter).toBe("Y");
    expect(d.axis.x1).toBe(d.axis.x2);
    expect(d.axis.x1).toBeCloseTo(d.before.x + d.before.w / 2);
  });

  it("marks the back edge before and the front edge after a turn about X", () => {
    const d = turnDrawn("x", 120, 60);
    // The back is the top of the picture, the front its bottom.
    expect(d.before.mark.y1).toBe(d.before.y);
    expect(d.before.mark.y2).toBe(d.before.y);
    expect(d.after.mark.y1).toBe(d.after.y + d.after.h);
    expect(d.axis.letter).toBe("X");
    expect(d.axis.y1).toBe(d.axis.y2);
  });

  it("draws the plate in the stock's proportions, inside the picture, and the origin stays bottom left", () => {
    for (const [w, h] of [[120, 60], [60, 120], [300, 20], [10, 10]]) {
      const d = turnDrawn("y", w, h);
      expect(d.before.w / d.before.h).toBeCloseTo(w / h);
      expect(d.after.w).toBeCloseTo(d.before.w);
      for (const p of [d.before, d.after]) {
        expect(p.x).toBeGreaterThanOrEqual(0);
        expect(p.x + p.w).toBeLessThanOrEqual(d.view.w);
        expect(p.y + p.h + 12).toBeLessThanOrEqual(d.view.h);
        expect(p.origin).toEqual({ x: p.x, y: p.y + p.h });
      }
      expect(d.arrow.x2).toBeLessThan(d.after.x);
      expect(d.arrow.x1).toBeGreaterThan(d.before.x + d.before.w);
    }
  });

  it("draws 2 to 1 for a stock with no size", () => {
    const d = turnDrawn("y", 0, 0);
    expect(d.before.w / d.before.h).toBeCloseTo(2);
  });
});

describe("the headings of a list with two turns in a row, and of a turn last", () => {
  const tl = "turned over about Y: the left edge is now on the right";
  it("says of a side that begins with a turn how the material lies on it, not as laid down", () => {
    const steps = [pocket("a"), turn("t1"), turn("t2"), pocket("c")];
    const said = [side("a", 1, 0), side("t1", 2, 1, tl), side("t2", 3, 2, null), side("c", 3, 2, null)];
    const heads = sideHeadings(steps, said, "o");
    expect(heads.map((h) => h?.name ?? null)).toEqual(["Side 1", null, "Side 2", "Side 3"]);
    expect(heads[2]!.lie).toBe("turned over about Y");
    expect(heads[3]!.lie).toBe("as laid down");
  });

  it("keeps each side's own words in a list of three sides", () => {
    const steps = [pocket("a"), turn("t1", "y"), pocket("b"), turn("t2", "x"), pocket("c")];
    const said = [side("a", 1, 0), side("t1", 2, 1, tl), side("b", 2, 1, tl), side("t2", 3, 2, "turned over about X: the back edge is now at the front"), side("c", 3, 2, "turned over about X: the back edge is now at the front")];
    const heads = sideHeadings(steps, said, "o");
    expect(heads[2]!.lie).toBe("turned over about Y");
    expect(heads[4]!.lie).toBe("turned over about X");
  });

  it("shows a heading after a turn that is last, and none otherwise", () => {
    const steps = [pocket("a"), turn("t")];
    const said = [side("a", 1, 0), side("t", 2, 1, tl)];
    expect(tailHeading(steps, said, "o")).toEqual({ side: 2, name: "Side 2", lie: "turned over about Y", origin: "o" });
    expect(sideHeadings(steps, said, "o").map((h) => h?.name ?? null)).toEqual(["Side 1", null]);
    expect(tailHeading([...steps, pocket("c")], [...said, side("c", 2, 1, tl)], "o")).toBeNull();
    expect(tailHeading([pocket("a")], [side("a", 1, 0)], "o")).toBeNull();
    expect(tailHeading(steps, [], "o")).toBeNull();
    expect(tailHeading([pocket("a"), turn("t", "y", true)], [side("a", 1, 0), side("t", 1, 0)], "o")).toBeNull();
  });

  it("is not offered to be duplicated, nor is any step done by hand", () => {
    expect(canDuplicate(turn("t").task)).toBe(false);
    expect(canDuplicate(pocket("p").task)).toBe(true);
  });

  it("gives a new turn the stock's material", () => {
    expect(turnStep([], "y", "maple").material).toBe("maple");
    expect(turnStep([]).material).toBe("hardwood");
  });
});

describe("a turn that is no turn over", () => {
  const task = (fields: Record<string, unknown>) => ({ type: "turn" as const, ...fields }) as import("../core/types").TurnStep;
  const frontUp = [[1, 0, 0], [0, 0, 1], [0, -1, 0]];

  it("names the line a move is about, Z too", () => {
    expect(aboutLetter("z")).toBe("Z");
    expect(aboutWords("z")).toBe("about Z");
    expect(aboutWords("x")).toBe("about X");
  });

  it("is made for a change of lie as its fewest moves, a turn over as it always was", () => {
    expect(turnStepFor([], moved(FIRST_LIE, ARROW_MOVES.tipAway)).task).toEqual({ type: "turn", about: "x", angle: 270 });
    expect(turnStepFor([], moved(moved(FIRST_LIE, ARROW_MOVES.tipAway), ARROW_MOVES.spinLeft)).task).toEqual({ type: "turn", moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] });
    expect(turnStepFor([], [[-1, 0, 0], [0, 1, 0], [0, 0, -1]]).task).toEqual(turnStep([]).task);
    expect(turnStepOf([turnStep([])], { about: "z", angle: 90 }).name).toBe("Turn over 2");
  });

  it("is told again about when its moves change, though about and angle alone do not show it", () => {
    const one = (fields: Record<string, unknown>) => sidesKey([{ ...turnStep([]), id: "t", task: task(fields) }]);
    const keys = [one({ about: "y", angle: 180 }), one({ about: "x", angle: 90 }), one({ about: "x", angle: 270 }), one({ about: "z", angle: 90 }), one({ moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] }), one({ moves: [{ about: "x", angle: 270 }, { about: "z", angle: 270 }] })];
    expect(new Set(keys).size).toBe(keys.length);
    expect(keys.some((key) => key.includes("undefined"))).toBe(false);
  });

  it("is said in the core's words, never as a swap of front and back", () => {
    const said = side("t", 2, 1, "stood on an edge: the front edge up, the face first underneath now at the front", {
      face: "front",
      up: "front",
      front: "bottom",
      rotation: frontUp,
      turn: "turned a quarter about X: the edge at the front comes up",
      moves: [{ about: "x", angle: 270, words: "Tip it away: the front edge comes up." }],
      ends: "Up: the front edge. At the front: the face first underneath.",
    });
    expect(turnSaid(task({ about: "x", angle: 270 }), said)).toBe("Tip it away: the front edge comes up.");
    expect(turnSaid(task({ about: "x", angle: 270 }), said)).not.toMatch(/swap|Turned over/);
    // Not said before the core has said it: nothing is made up.
    expect(turnSaid(task({ about: "x", angle: 270 }), undefined)).toBeNull();
    expect(turnSaid(task({ about: "z", angle: 90 }), undefined)).toBeNull();
  });

  it("says each move of a turn of two, one after the other", () => {
    const said = side("t", 2, 1, "x", {
      moves: [
        { about: "x", angle: 270, words: "Tip it away: the front edge comes up." },
        { about: "z", angle: 90, words: "Spin it a quarter left: the left edge comes to the front." },
      ],
      ends: "Up: the front edge. At the front: the left edge.",
    });
    expect(turnSaid(task({ moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] }), said)).toBe("Tip it away: the front edge comes up. Spin it a quarter left: the left edge comes to the front.");
  });

  it("keeps a turn over's sentence, and for a turn over from a lie that keeps no edge in its place, uses the core's", () => {
    expect(turnSaid(task({ about: "y", angle: 180 }), undefined)).toBe("Turned over about Y: the left edge is now on the right.");
    expect(turnSaid(task({ moves: [{ about: "x", angle: 90 }, { about: "x", angle: 90 }] }), undefined)).toBe("Turned over about X: the back edge is now at the front.");
    // After the face first up is spun, a turn over about Y does not swap left and right of the first lie: the core's words are said.
    const spun = [[0, -1, 0], [1, 0, 0], [0, 0, 1]];
    const after = moved(spun, { about: "y", angle: 180 });
    const said = side("t", 3, 2, "turned over and spun: the face first underneath up, the right edge now at the front", {
      rotation: after.map((row) => [...row]),
      moves: [{ about: "y", angle: 180, words: "Turn it over, left to right: the face first underneath comes up." }],
    });
    expect(turnSaid(task({ about: "y", angle: 180 }), said)).toBe("Turn it over, left to right: the face first underneath comes up.");
  });

  it("does not offer a new turn the name another has", () => {
    const first = turnStep([]);
    expect(turnStepFor([first], FIRST_LIE).name).toBe("Turn over 2");
  });
});
