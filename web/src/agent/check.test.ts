// What an agent is told of a step that cut into a part while the bar turned: never that the part is whole, nor that the step took
// nothing. No window and no core: the timelines are written out as the core gives them.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));

import type { CutRound, Found, Project, StockTimeline } from "../core/types";
import { pocket, project as projectOf } from "../model/testParts";
import type { Timeline } from "../state/store";
import { describeAgainst, describeHeldAt, describeLastCheck, describeLastStep, whyNoColours } from "./check";

const CUT: CutRound = { most: 0.5, along: 35.05, round: 120, area: 310 };
const NOTHING = { left: null, leftSloped: null, cutInto: null };
const WHERE = "0.5 mm of material out of the part while the bar turned, deepest 35.05 mm along the bar and 120 degrees round it";
const WHOLE = /as the part has it|nothing (cut|found)/;

interface Made {
  tied: boolean;
  /** What the summary has besides. */
  part?: Record<string, unknown>;
  cutInto?: Found;
  side?: boolean;
}

/** A list of one step that cut into the part as the bar turned. */
function listOf({ tied, part = {}, cutInto, side }: Made): StockTimeline {
  return {
    steps: [{ stepId: "a", tied, warnings: [], ...(side ? { side: { side: 1, face: "top" } } : {}), against: [{ model: 1, held: { ...NOTHING, cutInto: cutInto ?? null }, cutInto: null, cutRound: CUT }] }],
    models: [{ model: 1, name: "knob", unchecked: null, cells: 10, end: { ...NOTHING, cutInto: cutInto ?? null }, tied: null, drawn: null, [tied ? "tiedRound" : "drawnRound"]: { ...CUT, stepId: "a" }, ...part }],
    smallest: 0.05,
  } as unknown as StockTimeline;
}
const project: Project = projectOf([pocket("a", [])]);
const told = { most: 0.5, whileTheBarTurned: true, alongTheBar: 35.05, degreesRound: 120, area: 310 };
const endOf = (made: Made) => describeAgainst(listOf(made), project) as any;

describe("a cut into a part while the bar turned", () => {
  it("is what the step took, after that step and at the end of the list", () => {
    for (const tied of [true, false]) {
      const [held] = describeHeldAt(listOf({ tied }), project, 1).heldAtThisPoint!;
      expect(held.says).toBe(`this step took up to ${WHERE}`);
      expect(held.cutIntoByThisStep).toEqual(told);
      const [last] = describeLastStep(listOf({ tied }), project, 1).lastStepTook! as any[];
      expect(last).toMatchObject({ tookOutOfThePart: told, thisStepIsTiedToTheModel: tied });
    }
  });

  it("is in the part's summary with its step, a fault only of a step tied to the model", () => {
    const tied = endOf({ tied: true }).againstModels[0];
    expect(tied.says).toBe(`FAULT: a step tied to the model took up to ${WHERE} (a)`);
    expect(tied).toMatchObject({ tookOutByStepTiedToTheModel: { ...told, stepId: "a", step: "a" }, tookOutByDrawnStep: null });
    const drawn = endOf({ tied: false }).againstModels[0];
    expect(drawn.says).toBe(`a drawn step took up to ${WHERE}, as drawn (a)`);
    expect(drawn).toMatchObject({ tookOutByStepTiedToTheModel: null, tookOutByDrawnStep: { ...told, stepId: "a" } });
    expect(endOf({ tied: true }).againstMeaning).toContain("whileTheBarTurned");
  });

  it("is a fault of a lathe profile or a parting off, tied or not", () => {
    const lathe = { ...project, steps: [{ ...project.steps[0], task: { type: "lathe", model: 1 } }] } as unknown as Project;
    expect((describeAgainst(listOf({ tied: false }), lathe) as any).againstModels[0].says).toBe(`FAULT: a turning step took up to ${WHERE} (a)`);
  });

  it("is said by project_get, and where no cell of the stock seen from above has the part", () => {
    const lines = (made: Made) => describeLastCheck({ result: listOf(made), project, errors: [] } as unknown as Timeline, project).lastCheck!.get(1);
    expect(lines({ tied: true })).toContain(WHERE);
    expect(lines({ tied: true, part: { cells: 0 } })).toContain(WHERE);
  });

  it("stands beside what another step took with the bar standing", () => {
    const flat = { most: 1.25, at: [3, 4], area: 6, stepId: "a" };
    const part = endOf({ tied: false, part: { drawn: flat } }).againstModels[0];
    expect(part.says).toContain("a drawn step took up to 1.25 mm out of the part");
    expect(part.says).toContain(WHERE);
    expect(part.tookOutByDrawnStep).toMatchObject({ most: 1.25, at: [3, 4] });
    expect(part.tookOutByDrawnStepWhileTheBarTurned).toMatchObject(told);
  });

  it("may be the cut that stands at the end, which is then no fault of a step not known", () => {
    const part = endOf({ tied: false, cutInto: { most: 0.9, at: [35, 5], area: 40, cells: 4 } }).againstModels[0];
    expect(part.says).toContain("seen from above the stock stands up to 0.9 mm below the part, which may be what was cut while the bar turned");
    expect(part.says).not.toContain("FAULT");
    expect(part).toMatchObject({ cutIntoAtTheEnd: { most: 0.9 }, cutIntoWithNoStepKnown: null, cutIntoPerhapsWhileTheBarTurned: { most: 0.9 } });
  });

  it("is said of the side it was cut on, which is then not as the part has it", () => {
    const sides = [{ side: 1, face: "top", tied: null, drawn: null, end: NOTHING }, { side: 2, face: "bottom", tied: null, drawn: null, end: NOTHING }];
    for (const tied of [true, false]) {
      const [cut, other] = endOf({ tied, side: true, part: { sides } }).againstModels[0].sides;
      expect(cut.says).toContain(WHERE);
      expect(cut.says).not.toMatch(WHOLE);
      expect(cut[tied ? "tookOutByStepTiedToTheModel" : "tookOutByDrawnStep"]).toMatchObject({ ...told, stepId: "a" });
      expect(other).toMatchObject({ says: "this side is as the part has it", tookOutByStepTiedToTheModel: null, tookOutByDrawnStep: null });
    }
    // At a slant, where the end of the side is not read.
    const slant = [{ side: 1, face: null, angle: 30, tied: null, drawn: null }];
    expect(endOf({ tied: true, side: true, part: { sides: slant } }).againstModels[0].sides[0].says).not.toMatch(WHOLE);
  });

  it("leaves the answers of every other list as they were", () => {
    const list = listOf({ tied: true, part: { tiedRound: undefined } });
    delete list.steps[0].against![0].cutRound;
    const part = (describeAgainst(list, project) as any).againstModels[0];
    expect(part.says).toBe("the stock is as the part has it");
    expect(Object.keys(part).filter((key) => key.includes("BarTurned"))).toEqual([]);
    expect(part).toMatchObject({ tookOutByStepTiedToTheModel: null, tookOutByDrawnStep: null, cutIntoWithNoStepKnown: null });
    expect((describeAgainst(list, project) as any).againstMeaning).not.toContain("whileTheBarTurned");
    expect((describeLastStep(list, project, 1).lastStepTook![0] as any).tookOutOfThePart).toBeNull();
  });
});

describe("a cut made while the bar turned that was not checked", () => {
  /** A list of one such step, nothing found of it. */
  function unchecked(part: Record<string, unknown> = {}, side?: boolean): StockTimeline {
    const list = listOf({ tied: true, side, part: { tiedRound: undefined, notCheckedRoundSteps: ["a"], ...part } });
    const [against] = list.steps[0].against!;
    delete against.cutRound;
    against.notCheckedRound = true;
    return list;
  }
  const SAID = 'what "a" cut while the bar turned is not checked against the part';

  it("is never a part that is whole, nor a step that took nothing", () => {
    const answer = describeAgainst(unchecked(), project) as any;
    const [part] = answer.againstModels;
    expect(part.says).toBe(`nothing found in what was checked; ${SAID}`);
    expect(part.notCheckedRound).toMatchObject({ stepIds: ["a"], steps: ["a"] });
    expect(answer.againstMeaning).toContain("notCheckedRound");
    const [held] = describeHeldAt(unchecked(), project, 1).heldAtThisPoint! as any[];
    expect(held.says).toBe(`nothing found in what was checked; ${SAID}`);
    expect(held).toMatchObject({ notCheckedRound: true });
    expect(held.cutIntoByThisStep).toBeUndefined();
    const [last] = describeLastStep(unchecked(), project, 1).lastStepTook! as any[];
    expect(last.notCheckedRound).toBe(true);
    expect(last).not.toHaveProperty("tookOutOfThePart");
    expect(describeLastCheck({ result: unchecked({ cells: 0 }), project, errors: [] } as unknown as Timeline, project).lastCheck!.get(1)).toContain(SAID);
    const picture = { ...unchecked(), snapshots: [{}, {}] } as unknown as StockTimeline;
    const listed = { ...project, design: { ...project.design!, models: [{ id: 1 }] } } as unknown as Project;
    expect(whyNoColours(picture, listed, 1, 0.05)).toContain(SAID);
  });

  it("is no fault of a step not known where material is cut at the end, and leaves its side not whole", () => {
    const found = { most: 0.9, at: [35, 5], area: 40, cells: 4 };
    const [part] = (describeAgainst(unchecked({ end: { ...NOTHING, cutInto: found } }), project) as any).againstModels;
    expect(part.says).not.toContain("FAULT");
    expect(part).toMatchObject({ cutIntoWithNoStepKnown: null, cutIntoPerhapsWhileTheBarTurned: { most: 0.9 } });
    const sides = [{ side: 1, face: "top", tied: null, drawn: null, end: NOTHING }];
    const [side] = (describeAgainst(unchecked({ sides }, true), project) as any).againstModels[0].sides;
    expect(side.says).toBe(`nothing found in what was checked; ${SAID}`);
  });

  it("says what is left seen round, over the outline and for other steps", () => {
    const left = { most: 0.8, along: 12, round: 90, area: 20, volume: 5 };
    const list = unchecked({ notCheckedRoundSteps: undefined, leftRound: { overOutline: left, forOtherSteps: { ...left, most: 2 } } });
    delete list.steps[0].against![0].notCheckedRound;
    const answer = describeAgainst(list, project) as any;
    const [part] = answer.againstModels;
    expect(part.says).toContain("which turning leaves, up to 0.8 mm");
    expect(part.says).toContain("for other steps and no fault, up to 2 mm");
    expect(part.says).not.toContain("as the part has it");
    expect(part.leftRound).toMatchObject({ overOutline: { most: 0.8, alongTheBar: 12, degreesRound: 90 }, forOtherSteps: { most: 2 } });
    expect(answer.againstMeaning).toContain("leftRound");
  });
});
