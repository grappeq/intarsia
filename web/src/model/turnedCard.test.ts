import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Built, CutRound, LeftRound, PartChecked, PlacedModel, Project, Step, StockTimeline } from "../core/types";
import { cardOf, lineOf, type Card, type CardLine } from "./partCard";

const model = { id: 1, name: "Handle", at: [10, 5] } as unknown as PlacedModel;
const step = (id: string, name: string, task: Record<string, unknown>) => ({ id, name, task }) as unknown as Step;
const steps = [step("l", "Lathe profile", { type: "lathe", model: 1 }), step("o", "Part off", { type: "part_off", model: 1 })];
const project = { id: "p", name: "P", base: {}, design: { models: [model], regions: [], layers: [], height: 14 }, steps } as unknown as Project;

const cut: CutRound & { stepId: string } = { stepId: "l", most: 0.2, along: 32, round: 90, area: 3 };
const left = (most: number, along: number): LeftRound => ({ most, along, round: 45, area: 5, volume: 2 });
const nothing = { left: null, leftSloped: null, cutInto: null };
const part = (change: Partial<PartChecked> = {}): PartChecked => ({ model: 1, name: "Handle", unchecked: null, cells: 10, end: nothing, tied: null, drawn: null, ...change });

const file = (ids: string[], built: Partial<Built>) => ({ stepIds: ids, built: built as Built, complete: true, errors: [], problems: [] });
const card = (change: Partial<PartChecked>, files: StockTimeline["files"] = [], of: Project = project): Card => {
  const result = { steps: of.steps.map((s) => ({ stepId: s.id })), models: [part(change)], smallest: 0.05, files, snapshots: [{}] } as unknown as StockTimeline;
  return cardOf({ project: of, result }, of, model);
};
const lines = (of: Card): CardLine[] => {
  if (of.state !== "checked") throw new Error(of.state);
  return of.lines;
};
const texts = (of: Card) => lines(of).map((l) => l.text);
const standing = (over: Partial<NonNullable<Built["leftStanding"]>[number]> = {}) => ({ from: 17, to: 19, deep: 1.5, groove: true, ...over });

describe("the card of a turned part", () => {
  it("says a turned step's cut as a fault that names it, along the part, the angle on hover", () => {
    for (const key of ["drawnRound", "tiedRound"] as const) {
      const [line, ...rest] = lines(card({ [key]: cut }));
      expect(line).toMatchObject({ tone: "check", text: 'Cut into by "Lathe profile": up to 0.2 mm, 22 mm along', go: { to: "stock", at: 1 } });
      expect(line.title).toContain("90° round");
      expect(line.title).toContain("32 mm along the bar");
      expect(rest).toEqual([]);
    }
  });

  it("does not say by no step known what stands below a part a turned step cut, but perhaps that cut", () => {
    const end = { ...nothing, cutInto: { most: 0.9, at: [1, 1] as [number, number], area: 3, cells: 3 } };
    expect(texts(card({ end, drawnRound: cut }))).toEqual(["Cut into, perhaps as the bar turned: up to 0.9 mm", 'Cut into by "Lathe profile": up to 0.2 mm, 22 mm along']);
    expect(texts(card({ end, notCheckedRoundSteps: ["l"] }))).toEqual(["Cut into, perhaps as the bar turned: up to 0.9 mm", 'Not checked: what "Lathe profile" cut as the bar turned']);
    expect(texts(card({ end }))).toEqual(["Cut into, by no step known: up to 0.9 mm"]);
  });

  it("never reads a step not checked as nothing found", () => {
    const only = card({ notCheckedRoundSteps: ["l", "o"] });
    expect(lines(only)).toMatchObject([{ tone: "quiet", text: "Not checked: what 2 turning steps cut as the bar turned" }]);
    expect(lines(only)[0].go).toBeUndefined();
    expect(lineOf(only)?.text).toContain("Not checked");
  });

  it("says what is left for other steps and over the outline, and does not say it again as seen from above", () => {
    const end = { ...nothing, left: { most: 1.4, at: [28, 7] as [number, number], area: 3, cells: 3 } };
    const of = card({ end, leftRound: { forOtherSteps: left(1, 20), overOutline: left(1.5, 28) } });
    expect(texts(of)).toEqual(["Left for other steps: up to 1.0 mm", "Material left: up to 1.5 mm at 18 mm"]);
    expect(lines(of).every((l) => l.tone === "plain" && l.go)).toBe(true);
    // More seen from above than was found round the bar stays.
    const more = { ...nothing, left: { ...end.left, most: 4 } };
    expect(texts(card({ end: more, leftRound: { forOtherSteps: left(1, 20) } }))).toContain("Material left: up to 4.0 mm");
  });

  it("names a groove where a step's list has one at the place, of this part's own files", () => {
    const over = { leftRound: { overOutline: left(1.5, 28) } };
    expect(texts(card(over, [file(["l"], { leftStanding: [standing()] })]))).toEqual(["Material left: 1.5 mm in a groove at 17 mm"]);
    expect(texts(card(over, [file(["l"], { leftStanding: [standing({ from: 30, to: 32 })] })]))).toEqual(["Material left: up to 1.5 mm at 18 mm"]);
    expect(texts(card(over, [file(["l"], { leftStanding: [standing({ groove: false })] })]))).toEqual(["Material left: up to 1.5 mm at 18 mm"]);
    // A file that turns another part too does not say whose place it is.
    const two = { ...project, steps: [...steps, step("x", "Other", { type: "lathe", model: 2 })] };
    expect(texts(card(over, [file(["l", "x"], { leftStanding: [standing()] })], two))).toEqual(["Material left: up to 1.5 mm at 18 mm"]);
  });

  it("says how the part hangs after parting off", () => {
    const hangs = (neck: number) => [file(["o"], { parted: [{ model: 1, neck, at: 10 }] })];
    expect(lines(card({}, hangs(2)))).toMatchObject([{ tone: "plain", text: "By the chuck: held by a neck of 2 mm", go: { to: "stock", at: 2 } }]);
    expect(texts(card({}, hangs(0)))).toEqual(['By the chuck: cut free by "Part off"']);
    expect(texts(card({ cutLoose: { stepId: "o", at: [0, 0], area: 4 } }, hangs(0)))).toEqual(['Cut loose by "Part off": nothing holds it']);
  });

  const farOff = step("f", "Far off", { type: "part_off", model: 1, end: "far" });
  const two = { ...project, steps: [steps[0], farOff, steps[1]] };
  const parted = (id: string, neck: number, end?: "far") => file([id], { parted: [{ model: 1, neck, at: 10, ...(end ? { end } : {}) }] });

  it("has a row for each end that is parted off, naming it", () => {
    const of = card({}, [parted("f", 0, "far"), parted("o", 2)], two);
    expect(texts(of)).toEqual(["By the chuck: held by a neck of 2 mm", 'Far end: cut through by "Far off"']);
    expect(lines(of).map((l) => l.key)).toEqual(["parted", "parted-far"]);
    expect(texts(card({}, [parted("f", 0.6, "far")], two))).toEqual(["Far end: held by a neck of 0.6 mm"]);
  });

  it("says that a stem holds a held far end which a profile left and nothing parts off", () => {
    const stem = "Far end: still held by a stem";
    const bar = (change: object = {}, task: object = {}) =>
      ({ ...project, base: { held: "axis", farEnd: "tailstock" }, machine: {}, design: { ...project.design, models: [{ ...model, size: [30, 10, 10] }] }, steps: [step("l", "Lathe profile", { type: "lathe", model: 1, ...task }), farOff], ...change }) as unknown as Project;
    const shown = (of: Project, files: StockTimeline["files"] = [], cut = true) => {
      const result = { steps: of.steps.map((s) => ({ stepId: s.id, countsAsCut: cut })), models: [part()], smallest: 0.05, files, snapshots: [{}] } as unknown as StockTimeline;
      return texts(cardOf({ project: of, result }, of, of.design!.models![0]));
    };
    expect(shown(bar())).toContain(stem);
    expect(shown(bar({}, { to: 30 }))).toContain(stem);
    expect(shown(bar(), [parted("f", 0, "far")])).not.toContain(stem);
    expect(shown(bar(), [parted("o", 0)])).toContain(stem);
    expect(shown(bar(), [], false)).not.toContain(stem);
    expect(shown(bar({}, { to: 20 }))).not.toContain(stem);
    expect(shown(bar({}, { faces: { moves: "along", picked: [] } }))).not.toContain(stem);
    expect(shown(bar({ base: { held: "axis" } }))).not.toContain(stem);
  });
});
