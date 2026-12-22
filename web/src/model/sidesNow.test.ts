import { describe, expect, it } from "vitest";
import type { Design, Project, Step, StepSide, TurnStep } from "../core/types";
import { sidesCache } from "../state/sidesCache";
import { sidesKey } from "../state/turn";
import { stepWhereNew, stepWhereNow } from "../state/stepWhere";
import { FIRST_LIE, lieAfter } from "./lie";
import { pickView } from "./pickingFace";
import { faceUpOn } from "./shapeFaces";
import { sidesNow } from "./sidesNow";

const STOOD = lieAfter(FIRST_LIE, { about: "x", angle: 90 });
const AS_LAID = { thickness: 10, lie: FIRST_LIE };
const design = { width: 100, height: 70, scale: 1, regions: [] } as unknown as Design;
const step = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "contour" } } as unknown as Step);
const turn = (id: string, angle: 90 | 180 = 90, suppressed = false): Step => ({ id, name: id, material: "hardwood", regionIds: [], suppressed, task: { type: "turn", about: "x", angle } as TurnStep });
const project = (id: string, steps: Step[]): Project => ({ id, name: id, design, steps, tools: [], base: { thickness: 10, material: "hardwood" } }) as unknown as Project;
const side = (stepId: string, rotation: readonly (readonly number[])[], more: Partial<StepSide> = {}): StepSide =>
  ({ stepId, side: 1, sideName: "side 1", stretch: 0, face: "top", lie: null, rotation: rotation as number[][], ...more });

/** The answer the page holds: asked for `before`, and read for another list of the same project. */
async function answered(before: Project, sides: StepSide[]) {
  sidesCache.ask(before.id, sidesKey(before.steps), async () => sides);
  await Promise.resolve();
}

describe("where a step is cut while the core's answer is behind the list", () => {
  it("is as the turns leave it for a step added after a turn", async () => {
    const before = project("added", [turn("t")]);
    await answered(before, [side("t", STOOD, { side: 2, stretch: 1, face: "back" })]);
    const now = project("added", [turn("t"), step("new")]);
    expect(stepWhereNow(now, "new")).toEqual({ thickness: 70, lie: STOOD });
  });

  it("is as the turns leave it with no answer at all, as on a project just opened", () => {
    const opened = project("opened", [step("a"), turn("t"), step("b")]);
    expect(stepWhereNow(opened, "b")).toEqual({ thickness: 70, lie: STOOD });
    expect(stepWhereNow(opened, "a")).toEqual(AS_LAID);
    expect(stepWhereNew([], opened.steps, {}, opened).thickness).toBe(70);
  });

  it("follows a turn put above a step, one changed, and one suppressed", async () => {
    await answered(project("moved", [turn("t"), step("b")]), [side("t", STOOD, { side: 2, stretch: 1 }), side("b", STOOD, { side: 2, stretch: 1 })]);
    expect(stepWhereNow(project("moved", [turn("t", 180), step("b")]), "b").thickness).toBe(10);
    expect(stepWhereNow(project("moved", [turn("t", 90, true), step("b")]), "b")).toEqual(AS_LAID);
    expect(stepWhereNow(project("moved", [step("b"), turn("t")]), "b").thickness).toBe(10);
  });

  it("gives the face up and the view of the lie the list has now", () => {
    const steps = [turn("t"), step("b")];
    const sides = sidesNow([], steps);
    expect(faceUpOn(sides, "b", steps)).toBe("back");
    expect(pickView(sides, steps, "b", null)).toEqual({ side: 2, face: "back", lie: STOOD });
  });
});

describe("the sides the page reads", () => {
  it("are the core's own where they fit the list, and none for a list with no turn", () => {
    const steps = [step("a"), turn("t"), step("b")];
    const core = [side("a", FIRST_LIE), side("t", STOOD, { side: 2, stretch: 1, lie: "stood" }), side("b", STOOD, { side: 2, stretch: 1, lie: "stood" })];
    expect(sidesNow(core, steps)).toBe(core);
    const none: StepSide[] = [];
    expect(sidesNow(none, [step("a")])).toBe(none);
  });

  it("keep the core's words only for a lie that still holds, and are the same list when asked again", () => {
    const steps = [turn("t"), step("b"), step("c")];
    const core = [side("t", STOOD, { side: 2, stretch: 1, lie: "stood" }), side("b", FIRST_LIE, { lie: "as it was" })];
    const now = sidesNow(core, steps);
    expect(now.map((one) => [one.stepId, one.side, one.lie])).toEqual([["t", 2, "stood"], ["b", 2, null], ["c", 2, null]]);
    expect(sidesNow(core, steps)).toBe(now);
  });
});

describe("side numbers after a turn that changes nothing", () => {
  const still = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", moves: [{ about: "z", angle: 90 }, { about: "z", angle: 270 }] } as TurnStep });
  const flat = (stepId: string, number: number) => side(stepId, FIRST_LIE, { side: number, sideName: `side ${number}`, stretch: number - 1 });
  const numbers = (sides: StepSide[]) => sides.map((one) => [one.stepId, one.side, one.stretch, one.sideName]);

  it("count it when it is added", () => {
    const now = sidesNow([flat("a", 1), flat("b", 1)], [step("a"), still("n"), step("b")]);
    expect(numbers(now)).toEqual([["a", 1, 0, "side 1"], ["n", 2, 1, "side 2"], ["b", 2, 1, "side 2"]]);
  });

  it("follow it when it is moved", () => {
    const now = sidesNow([flat("n", 2), flat("a", 2)], [step("a"), still("n")]);
    expect(numbers(now)).toEqual([["a", 1, 0, "side 1"], ["n", 2, 1, "side 2"]]);
  });

  it("drop it when it is taken out, the only turn or the last step", () => {
    expect(numbers(sidesNow([flat("a", 1), flat("n", 2), flat("b", 2)], [step("a"), step("b")]))).toEqual([["a", 1, 0, "side 1"], ["b", 1, 0, "side 1"]]);
    const two = [still("n"), step("a")];
    expect(numbers(sidesNow([flat("n", 2), flat("a", 2), flat("m", 3)], two))).toEqual([["n", 2, 1, "side 2"], ["a", 2, 1, "side 2"]]);
  });
});
