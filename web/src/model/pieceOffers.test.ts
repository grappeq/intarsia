import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, Step, StepType } from "../core/types";
import { newProject, newStep } from "../state/model";
import { pieceOffers, pieceTarget, pieceWords, withPiecesAdded } from "./pieceOffers";
import { stepPicked } from "./levels";
import { tieOf, withTie } from "./tie";

const setup = newProject().setup;
const square = (x: number, s: number): [number, number][] => [[x, 0], [x + s, 0], [x + s, s], [x, s]];
// An outline of a floor "c" in three pieces (the highest floor first), a level "b" that is not split, and "a".
const C = "c/p@1";
const C1 = "c/p@2";
const C2 = "c/p@3";
const outline = (id: number): DesignRegion => ({
  id,
  outer: square(0, 20),
  holes: [],
  feature: {
    model: 1,
    key: `k${id}`,
    kind: "outline",
    floor: 0,
    areas: [
      { key: "a", floor: 8, outer: square(0, 20) },
      { key: C, floor: 5, outer: square(0, 6) },
      { key: C1, floor: 5, outer: square(8, 3) },
      { key: C2, floor: 5, outer: square(12, 3) },
      { key: "b", floor: 2, outer: square(0, 4) },
    ],
  },
});
const design = (...ids: number[]): Design => ({ sourceName: "", width: 300, height: 100, scale: 1, mirror: false, regions: ids.map(outline), models: [{ id: 1, fingerprint: "a".repeat(64), name: "p.step", up: "+z", at: [0, 0], size: [80, 60, 12] }] });
const tied = (ids: number[], tie = {}, type: StepType = "pocket"): Step => withTie(newStep(type, ids, [], setup), tie);
const row = (shape: number, key: string, letter: string) => ({ shape, key, letter });
const rowsOf = (...members: ReturnType<typeof row>[][]) => members.map((m) => ({ id: `${m[0].shape}/${m[0].key}`, members: m }));
const d = design(13);

describe("what a pocket can add of a level's pieces", () => {
  it("offers the 2 others for one piece held, on its row, with the level's letter", () => {
    const step = tied([13], { levels: { "13": [C1] } });
    const offers = pieceOffers(step, d, rowsOf([row(13, C1, "C1")]));
    expect(offers.get(`13/${C1}`)).toEqual([{ shape: 13, keys: [C, C2], letter: "C" }]);
  });

  it("names a level by its largest piece's letter, whichever piece is held or shown", () => {
    const only = (letter: string, rest: Record<string, string> = {}) => {
      const step = tied([13], { levels: { "13": [C1] } });
      const rows = rowsOf([row(13, C1, letter)], ...Object.entries(rest).map(([k, l]) => [row(13, k, l)]));
      return pieceOffers(step, d, rows).get(`13/${C1}`)![0].letter;
    };
    // Held "Top-1" only: the text rule strips the dash and the number.
    expect(only("Top-1")).toBe("Top");
    expect(only("Top 2-1")).toBe("Top 2");
    expect(only("AA12")).toBe("AA");
    // The largest piece's letter is taken where the rows say it, held or not.
    expect(only("Top 2-1", { [C]: "Top 2" })).toBe("Top 2");
    const two = design(13, 14);
    const step = tied([13, 14], { levels: { "13": [C1], "14": [C1] } });
    const offers = pieceOffers(step, two, rowsOf([row(13, C1, "Top-1")], [row(14, C1, "Top-1")]));
    expect(offers.get(`13/${C1}`)![0].letter).toBe("13 Top");
    expect(offers.get(`14/${C1}`)![0].letter).toBe("14 Top");
  });

  it("gives one folded row an offer for each of two outlines' levels, in the row's order", () => {
    const two = design(13, 14);
    const step = tied([13, 14], { levels: { "13": [C], "14": [C2] } });
    const rows = [{ id: "r", members: [row(13, C, "C"), row(14, C2, "C2")] }];
    const offers = pieceOffers(step, two, rows);
    expect([...offers.keys()]).toEqual(["r"]);
    expect(offers.get("r")).toEqual([
      { shape: 13, keys: [C1, C2], letter: "13C" },
      { shape: 14, keys: [C, C1], letter: "14C" },
    ]);
  });

  it("offers on the first row of a level only, where its pieces are in rows of their own or a folded row", () => {
    const step = tied([13], { levels: { "13": [C, C1, "a"] } });
    const rows = rowsOf([row(13, "a", "A")], [row(13, C, "C"), row(13, C1, "C1")]);
    const offers = pieceOffers(step, d, rows);
    expect([...offers.keys()]).toEqual([`13/${C}`]);
    expect(offers.get(`13/${C}`)![0].keys).toEqual([C2]);
    const apart = pieceOffers(step, d, rowsOf([row(13, C, "C")], [row(13, C1, "C1")]));
    expect([...apart.keys()]).toEqual([`13/${C}`]);
  });

  it("offers none for the whole level, the whole outline, a level that is not split or no pocket", () => {
    expect(pieceOffers(tied([13], { levels: { "13": [C, C1, C2] } }), d, rowsOf([row(13, C, "C")])).size).toBe(0);
    expect(pieceOffers(tied([13]), d, rowsOf([row(13, C, "C")])).size).toBe(0);
    expect(pieceOffers(tied([13], { levels: { "13": ["a", "b"] } }), d, rowsOf([row(13, "a", "A"), row(13, "b", "B")])).size).toBe(0);
    expect(pieceOffers(tied([13], { levels: { "13": [C] } }, "contour"), d, rowsOf([row(13, C, "C")])).size).toBe(0);
  });

  it("counts a lost piece neither as held nor as missing", () => {
    const lost = tied([13], { levels: { "13": [C, C1, "gone/p@9"] } });
    expect(pieceOffers(lost, d, rowsOf([row(13, C, "C")])).get(`13/${C}`)![0].keys).toEqual([C2]);
    const full = tied([13], { levels: { "13": [C, C1, C2, "c/p@9"] } });
    expect(pieceOffers(full, d, rowsOf([row(13, C, "C")])).size).toBe(0);
  });

  it("gives each of two outlines its own offer, with the outline's id before the letter", () => {
    const two = design(13, 14);
    const step = tied([13, 14], { levels: { "13": [C], "14": [C2] } });
    const offers = pieceOffers(step, two, rowsOf([row(13, C, "C")], [row(14, C2, "C2")]));
    expect(offers.get(`13/${C}`)![0]).toMatchObject({ shape: 13, letter: "13C", keys: [C1, C2] });
    expect(offers.get(`14/${C2}`)![0]).toMatchObject({ shape: 14, letter: "14C", keys: [C, C1] });
  });
});

describe("the words and the pointing", () => {
  it("say the count and the letter, singular and plural, prefixed and Top", () => {
    expect(pieceWords({ shape: 13, keys: [C, C1], letter: "C" })).toEqual({ label: "+ 2 of C", title: "Add the 2 other levels of C", aria: "Add the 2 other levels of C, of shape 13" });
    expect(pieceWords({ shape: 13, keys: [C], letter: "13C" })).toMatchObject({ label: "+ 1 of 13C", title: "Add the 1 other level of 13C" });
    expect(pieceWords({ shape: 13, keys: [C], letter: "13 Top" }).title).toBe("Add the 1 other level of 13 Top");
    const step = tied([13, 14], { levels: { "13": [C], "14": [C] } });
    expect(pieceOffers(step, design(13, 14), rowsOf([row(13, C, "Top")], [row(14, C, "Top")])).get(`13/${C}`)![0].letter).toBe("13 Top");
  });

  it("point at the pieces it adds", () => {
    expect(pieceTarget({ shape: 13, keys: [C, C2], letter: "C" })).toEqual({ shape: 13, key: C, alsoLevels: [{ shape: 13, key: C2 }] });
    expect(pieceTarget({ shape: 13, keys: [C], letter: "C" })).toEqual({ shape: 13, key: C });
  });
});

describe("adding the pieces", () => {
  it("puts them in the outline's order, keeps what was typed and what else is picked, as one new step", () => {
    const step = tied([13], { levels: { "13": [C1, "a"] }, levelCuts: { "13": { [C1]: { start: 1 } } }, margin: 3 });
    const offer = pieceOffers(step, d, rowsOf([row(13, C1, "C1")])).get(`13/${C1}`)![0];
    const next = withPiecesAdded(step, d, offer);
    expect(stepPicked(next).levels).toEqual({ "13": ["a", C, C1, C2] });
    expect(tieOf(next)?.levelCuts).toEqual(tieOf(step)?.levelCuts);
    expect(tieOf(next)?.margin).toBe(3);
    expect(next.regionIds).toEqual([13]);
    // Added again, nothing more is offered.
    expect(pieceOffers(next, d, rowsOf([row(13, C, "C")])).size).toBe(0);
  });

  it("changes only its outline when two are in one step, and keeps a lost piece", () => {
    const two = design(13, 14);
    const step = tied([13, 14], { levels: { "13": [C, "gone"], "14": [C2] } });
    const offer = pieceOffers(step, two, rowsOf([row(13, C, "C")], [row(14, C2, "C2")])).get(`13/${C}`)![0];
    expect(stepPicked(withPiecesAdded(step, two, offer)).levels).toEqual({ "13": [C, C1, C2, "gone"], "14": [C2] });
  });

  it("leaves a step as it is where its outline is held whole", () => {
    const step = tied([13]);
    expect(withPiecesAdded(step, d, { shape: 13, keys: [C], letter: "C" })).toBe(step);
  });
});
