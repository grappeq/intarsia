// A Facing and a step that turned the bar as it cut, each cut into the same part, in one list: the part's card has a row for each and
// an agent a line for each, with its own step, and neither under the other's name.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));

import { describeAgainst, describeHeldAt, describeLastStep } from "../agent/check";
import type { Found, PartChecked, PlacedModel, Project, SideChecked, StockTimeline } from "../core/types";
import { cardOf } from "./partCard";

const NOTHING = { left: null, leftSloped: null, cutInto: null };
const found = (most: number): Found => ({ most, at: [3, 4], area: 6, cells: 4 });
const FACED = { ...found(0.3), stepId: "f" };
const ROUND = { most: 0.5, along: 35, round: 120, area: 310, stepId: "l" };
const model = { id: 1, name: "Handle", at: [10, 5] } as unknown as PlacedModel;
const step = (id: string, name: string, task: object) => ({ id, name, regionIds: [], task });
const turning = { lathe: step("l", "Profile", { type: "lathe", model: 1 }), part_off: step("l", "Part off", { type: "part_off", model: 1 }) };
const of = (type: keyof typeof turning): Project =>
  ({ id: "p", name: "P", base: { held: "axis" }, design: { models: [model], regions: [], layers: [] }, steps: [step("f", "Level", { type: "facing" }), turning[type], step("d", "Engrave", { type: "engrave" })] }) as unknown as Project;
const project = of("lathe");

/** The list with both cuts in it, and what else the part has. */
function listOf(change: Partial<PartChecked> = {}): StockTimeline {
  const { stepId: _, ...cutRound } = ROUND;
  const against = (more: object) => [{ model: 1, held: NOTHING, cutInto: null, ...more }];
  const side = { side: 1, face: "top" };
  return {
    steps: [
      { stepId: "f", tied: false, warnings: [], side, against: against({ cutInto: found(0.3) }) },
      { stepId: "l", tied: false, warnings: [], side, against: against(change.notCheckedRoundSteps ? { notCheckedRound: true } : { cutRound }) },
      { stepId: "d", tied: false, warnings: [], side, against: against({}) },
    ],
    models: [{ model: 1, name: "Handle", unchecked: null, why: null, cells: 10, end: NOTHING, tied: null, faced: FACED, drawn: null, drawnRound: ROUND, ...change }],
    smallest: 0.05,
    snapshots: [{}],
  } as unknown as StockTimeline;
}
const linesOf = (change: Partial<PartChecked> = {}, p = project) => {
  const card = cardOf({ project: p, result: listOf(change) }, p, model);
  if (card.state !== "checked") throw new Error(card.state);
  return card.lines;
};
const part = (change: Partial<PartChecked> = {}, p = project) => (describeAgainst(listOf(change), p) as any).againstModels[0];
const side = (change: Partial<SideChecked>): SideChecked => ({ side: 1, sideName: "side 1", face: "top", tied: null, drawn: null, end: NOTHING, ...change }) as SideChecked;

const FACING_SAYS = "FAULT: a Facing took up to 0.3 mm out of the part (Level)";
const ROUND_SAYS = "up to 0.5 mm of material out of the part while the bar turned, deepest 35 mm along the bar and 120 degrees round it";

describe("a Facing and a turning step that each cut into a part", () => {
  it("have a row each on the card, both faults, each to its own step", () => {
    for (const [type, name] of [["lathe", "Profile"], ["part_off", "Part off"]] as const) {
      expect(linesOf({}, of(type))).toMatchObject([
        { key: "faced", tone: "check", text: 'Cut into by "Level": up to 0.3 mm', go: { to: "stock", at: 1 } },
        { key: "drawnRound", tone: "check", text: `Cut into by "${name}": up to 0.5 mm, 25 mm along`, go: { to: "stock", at: 2 } },
      ]);
    }
  });

  it("stand beside a drawn step's cut, which is no fault", () => {
    const lines = linesOf({ drawn: { ...found(0.2), stepId: "d" } });
    expect(lines.map((l) => [l.key, l.tone])).toEqual([["faced", "check"], ["drawnRound", "check"], ["drawn", "plain"]]);
  });

  it("have a row each where the list has sides, the Facing's of its side and once", () => {
    const lines = linesOf({ sides: [side({ faced: FACED }), side({ side: 2, sideName: "side 2", face: "bottom" })] });
    expect(lines.filter((l) => l.tone === "check").map((l) => l.text).sort()).toEqual(['Cut into by "Profile": up to 0.5 mm, 25 mm along', 'Side 1 · Cut into by "Level": up to 0.3 mm'].sort());
    expect(lines.some((l) => /as the part has it/.test(l.text))).toBe(false);
  });

  it("keep the Facing's row beside a turning step not checked, and what stands deeper is perhaps that step's", () => {
    const unlooked = { drawnRound: undefined, notCheckedRoundSteps: ["l"] };
    expect(linesOf({ ...unlooked, end: { ...NOTHING, cutInto: found(0.3) } }).map((l) => l.text)).toEqual(['Cut into by "Level": up to 0.3 mm', 'Not checked: what "Profile" cut as the bar turned']);
    expect(linesOf({ ...unlooked, end: { ...NOTHING, cutInto: found(0.9) } }).map((l) => l.text)).toEqual([
      'Cut into by "Level": up to 0.3 mm',
      "Cut into, perhaps as the bar turned: up to 0.9 mm",
      'Not checked: what "Profile" cut as the bar turned',
    ]);
    const says = part({ ...unlooked, end: { ...NOTHING, cutInto: found(0.9) } });
    expect(says.says).toContain(FACING_SAYS);
    expect(says).toMatchObject({ cutIntoWithNoStepKnown: null, cutIntoPerhapsWhileTheBarTurned: { most: 0.9 }, notCheckedRound: { stepIds: ["l"] } });
  });

  it("are a FAULT each for an agent, under names of their own", () => {
    const answer = part();
    expect(answer.says).toBe(`${FACING_SAYS}; FAULT: a turning step took ${ROUND_SAYS} (Profile)`);
    expect(answer).toMatchObject({ tookOutByFacing: { most: 0.3, stepId: "f", step: "Level" }, tookOutByDrawnStep: { most: 0.5, whileTheBarTurned: true, stepId: "l", step: "Profile" }, tookOutByStepTiedToTheModel: null });
    const meaning = (describeAgainst(listOf(), project) as any).againstMeaning;
    expect(meaning).toContain("(tookOutByFacing) made a FAULT");
    expect(meaning).toContain("one by a lathe profile or a parting off is a FAULT");
  });

  it("are a FAULT each of their side", () => {
    const [one] = part({ sides: [side({ faced: FACED })] }).sides;
    expect(one.says).toBe(`FAULT: a turning step of this side took ${ROUND_SAYS}; FAULT: a Facing of this side took up to 0.3 mm out of the part`);
    expect(one).toMatchObject({ tookOutByFacing: { stepId: "f" }, tookOutByDrawnStep: { stepId: "l", whileTheBarTurned: true } });
  });

  it("are told after their own step alone", () => {
    const at = (n: number) => [(describeHeldAt(listOf(), project, n).heldAtThisPoint as any[])[0], (describeLastStep(listOf(), project, n).lastStepTook as any[])[0]];
    const [held, last] = at(1);
    expect(held).toMatchObject({ says: "FAULT: this Facing took up to 0.3 mm out of the part", cutIntoByThisStep: { most: 0.3 } });
    expect(last).toMatchObject({ says: "FAULT: this Facing took up to 0.3 mm out of the part", tookOutOfThePart: { most: 0.3 } });
    const [turned, lastTurned] = at(2);
    expect(turned.says).toBe(`this step took ${ROUND_SAYS}`);
    expect(lastTurned).toMatchObject({ tookOutOfThePart: { most: 0.5, whileTheBarTurned: true } });
    expect(JSON.stringify([turned, lastTurned])).not.toContain("Facing");
  });

  it("say a Facing's cut after a turning step not checked, with what was not checked", () => {
    const list = listOf({ drawnRound: undefined, notCheckedRoundSteps: ["l"] });
    [list.steps[0], list.steps[1]] = [list.steps[1], list.steps[0]];
    const [held] = describeHeldAt(list, project, 2).heldAtThisPoint as any[];
    expect(held.says).toBe('FAULT: this Facing took up to 0.3 mm out of the part; what "Profile" cut while the bar turned is not checked against the part');
    const [last] = describeLastStep(list, project, 1).lastStepTook as any[];
    expect(last).toMatchObject({ notCheckedRound: true });
    expect(last).not.toHaveProperty("tookOutOfThePart");
  });
});
