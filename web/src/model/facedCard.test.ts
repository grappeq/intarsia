// A Facing's cut into a part, on the part's card and on a slant's page: a fault, with a row of its own.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Found, PartChecked, PlacedModel, Project, SideChecked, StockTimeline } from "../core/types";
import { cardOf, unaccountedCut, type CardLine } from "./partCard";
import { slantMarks } from "./slantMarks";

const found = (most: number): Found => ({ most, at: [3, 4], area: 6, cells: 4 });
const by = (stepId: string, most: number) => ({ ...found(most), stepId });
const NOTHING = { left: null, leftSloped: null, cutInto: null };
const end = (most: number) => ({ ...NOTHING, cutInto: found(most) });

const model = { id: 1, name: "Block" } as unknown as PlacedModel;
const step = (id: string, name: string, type: string) => ({ id, name, task: { type } });
const project = {
  base: { held: "bed" },
  design: { models: [model], regions: [], layers: [] },
  steps: [step("t", "Rebate", "pocket"), step("f", "Facing 1", "facing"), step("d", "Engrave", "engrave")],
} as unknown as Project;
const onAxis = { ...project, base: { held: "axis" } } as unknown as Project;

const part = (change: Partial<PartChecked>): PartChecked => ({ model: 1, name: "Block", unchecked: null, why: null, cells: 100, end: NOTHING, tied: null, drawn: null, ...change });
const result = (p: PartChecked, steps: unknown[] = [{ stepId: "t" }, { stepId: "f" }, { stepId: "d" }]) =>
  ({ steps, models: [p], smallest: 0.05, snapshots: [] }) as unknown as StockTimeline;

function lines(change: Partial<PartChecked>): CardLine[] {
  const card = cardOf({ project, result: result(part(change)) }, project, model);
  if (card.state !== "checked") throw new Error(card.state);
  return card.lines;
}
const row = (change: Partial<PartChecked>, key: string) => lines(change).find((l) => l.key === key);

describe("the card's row of a Facing's cut, with no turn", () => {
  it("is a fault that goes to the Facing's step", () => {
    expect(row({ faced: by("f", 1) }, "faced")).toMatchObject({
      tone: "check",
      text: 'Cut into by "Facing 1": up to 1.0 mm',
      title: expect.stringMatching(/^"Facing 1", a Facing, took 1\.0 mm out of the part.*The picture after that step shows it\. The file is still given\.$/),
      go: expect.objectContaining({ to: "stock", at: 2 }),
    });
    expect(row({ faced: by("f", 1) }, "faced")!.title).not.toContain("depths from the part");
  });

  it("says a facing where the step has no name", () => {
    expect(row({ faced: by("gone", 1) }, "faced")).toMatchObject({ text: "Cut into by a facing: up to 1.0 mm", title: expect.stringMatching(/^A facing took /) });
  });

  it("accounts for the cut that stands, unless that is deeper", () => {
    expect(row({ faced: by("f", 1), end: end(1) }, "cut")).toBeUndefined();
    expect(row({ faced: by("f", 1), end: end(1.04) }, "cut")).toBeUndefined();
    expect(row({ faced: by("f", 1), end: end(1.05) }, "cut")).toBeDefined();
  });

  it("is kept after the cut is filled again", () => {
    expect(row({ faced: by("f", 1), end: NOTHING }, "faced")).toBeDefined();
  });

  it("stands after a tied step's row, beside a drawn step's", () => {
    const keys = lines({ tied: by("t", 2), faced: by("f", 1), drawn: by("d", 0.5) }).map((l) => l.key);
    expect(keys).toEqual(["tied", "faced", "drawn"]);
  });

  it("is not there where no Facing cut", () => {
    for (const faced of [undefined, null]) {
      expect(lines({ faced }).map((l) => l.key)).toEqual(["none"]);
      expect(row({ faced, end: end(1) }, "cut")).toBeDefined();
    }
  });
});

describe("the cut no step named accounts for", () => {
  it("counts a Facing's among those named", () => {
    expect(unaccountedCut(part({ faced: by("f", 1), end: end(1) }), 0.05)).toBeNull();
    expect(unaccountedCut(part({ faced: by("f", 1), end: end(2) }), 0.05)).toMatchObject({ most: 2 });
    expect(unaccountedCut(part({ tied: by("t", 2), faced: by("f", 1), end: end(2) }), 0.05)).toBeNull();
    expect(unaccountedCut(part({ tied: by("t", 1), faced: by("f", 2), end: end(2) }), 0.05)).toBeNull();
  });
});

const side = (change: Partial<SideChecked>): SideChecked => ({ side: 2, sideName: "side 2", face: null, angle: 30, tied: null, drawn: null, end: NOTHING, ...change });

describe.each([
  ["at a quarter angle", { face: "back" as const, angle: undefined }, "Side 2"],
  ["at a slant", {}, "Side 2 at 30°"],
])("a side's row of a Facing's cut %s", (_, how, label) => {
  it("is a fault, with no quiet row and no row by no step known", () => {
    const sides = [side({ ...how, faced: by("f", 1), end: end(1) })];
    const rows = lines({ faced: by("f", 1), sides });
    expect(rows.find((l) => l.key === "side2-faced")).toMatchObject({
      tone: "check",
      text: `${label} · Cut into by "Facing 1": up to 1 mm`,
      title: expect.stringMatching(/^"Facing 1", a Facing cut from side 2, took 1 mm out of the part/),
    });
    expect(rows.map((l) => l.key)).not.toContain("faced");
    expect(rows.map((l) => l.key)).not.toContain("side2-cut");
    expect(rows.map((l) => l.key)).not.toContain("side2-clean");
  });

  it("is not clean where the cut was filled again", () => {
    const rows = lines({ sides: [side({ ...how, faced: by("f", 1) })] });
    expect(rows.map((l) => l.key)).toContain("side2-faced");
    expect(rows.some((l) => l.text.includes("As the part has it"))).toBe(false);
  });

  it("stands after the side's tied row", () => {
    const keys = lines({ sides: [side({ ...how, tied: by("t", 2), faced: by("f", 1), drawn: by("d", 0.5) })] }).map((l) => l.key);
    expect(keys.filter((k) => k.startsWith("side2-"))).toEqual(["side2-tied", "side2-faced", "side2-drawn"]);
  });
});

describe("the marks of a Facing's cut on a slant's page", () => {
  const marks = (change: Partial<SideChecked>, steps: unknown[] = []) => {
    const r = result(part({ sides: [side(change)] }), steps);
    return slantMarks({ project: onAxis, result: r }, onAxis, 30);
  };
  const stepCut = (stepId: string) => [{ stepId, tied: false, side: { side: 2, face: null, angle: 30 }, against: [{ model: 1, held: NOTHING, cutInto: found(1) }] }];

  it("marks the card's row as a fault", () => {
    expect(marks({ faced: by("f", 1) })).toEqual([{ x: 3, y: 4, tone: "check", text: 'Side 2 at 30° · Cut into by "Facing 1": up to 1 mm' }]);
  });

  it("says a Facing step's own cut as a fault, and a drawn step's as drawn", () => {
    expect(marks({}, stepCut("f"))).toEqual([{ x: 3, y: 4, tone: "check", text: 'Side 2 at 30° · Cut into by "Facing 1": up to 1 mm' }]);
    expect(marks({}, stepCut("d"))).toEqual([{ x: 3, y: 4, tone: "plain", text: 'Side 2 at 30° · Cut as drawn by "Engrave": up to 1 mm' }]);
  });
});
