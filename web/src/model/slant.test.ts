// A list that turns a bar to a slant, before the page has screens for one: what is made of the core's answers is made without a throw,
// and says nothing untrue of how the bar lies or of what was checked.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { PartChecked, PlacedModel, Project, Step, StepSide, StockTimeline, TimelineStep } from "../core/types";
import { betweenAs } from "../agent/between";
import { describeAgainst, describeHeldAt, describeLastStep } from "../agent/check";
import { notCheckedAs, notCheckedLine } from "../agent/notChecked";
import { lieSaid, sideSaid } from "../agent/turn";
import { axisSizeWords } from "../state/axisList";
import { fileSideLines } from "../state/exportSide";
import { boardSize, lieShownKey } from "./boardLying";
import { lookChoices } from "./lookFaces";
import { partsAtStep } from "./lyingAt";
import { cardOf } from "./partCard";
import { sidesNow } from "./sidesNow";
import { hasSlantTurn, isSlantAngle, isSlantRotation, slantRotation } from "./slant";
import { stepWaiting } from "./undersideWaits";

const UNTRUE = /not at hand|ends the material standing|ends with the material standing|across an edge|as the part has|null|undefined|NaN/;

const slantSide = (stepId: string, change: Partial<StepSide> = {}): StepSide => ({
  stepId,
  side: 2,
  sideName: "side 2",
  face: null,
  up: null,
  front: null,
  stretch: 1,
  lie: "turned to 30°, between the face first up and the back face",
  rotation: slantRotation(30),
  size: [100, 61.96, 67.32],
  angle: 30,
  ...change,
});
const first = (stepId: string): StepSide => ({ stepId, side: 1, sideName: "side 1", face: "top", up: "top", front: "front", stretch: 0, lie: null, rotation: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], angle: 0 });

const none = { left: null, leftSloped: null, cutInto: null };
const model = { id: 1, name: "plate.step" } as unknown as PlacedModel;
const project = {
  id: "p",
  name: "P",
  base: { thickness: 40, material: "hardwood", held: "axis" },
  design: { width: 100, height: 40, scale: 1, models: [model], regions: [], layers: [] },
  steps: [
    { id: "a", name: "Face", regionIds: [], task: { type: "facing" } },
    { id: "t", name: "Turn", regionIds: [], task: { type: "turn", to: 30 } },
    { id: "b", name: "Face again", regionIds: [], task: { type: "facing" } },
  ],
} as unknown as Project;
const steps = project.steps;

const part: PartChecked = {
  model: 1,
  name: "plate.step",
  unchecked: null,
  why: null,
  cells: 100,
  end: none,
  tied: null,
  drawn: null,
  sides: [
    { side: 1, sideName: "side 1", face: "top", tied: null, drawn: null, end: none },
    { side: 2, sideName: "side 2", face: null, angle: 30, tied: null, drawn: null, notChecked: true },
  ] as never,
  notCheckedOn: [2],
  betweenUnsaid: "hasSlant",
  notSaid: ["What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand: side 2.", "What is left between the sides, what still joins and the tabs held are not said: the list turns the bar to a slant."],
};

const timelineStep = (stepId: string, side: StepSide): TimelineStep => ({ stepId, side, against: [{ model: 1, held: none, cutInto: null }], errors: [], warnings: [], suppressed: false, byHand: false, file: 0 }) as unknown as TimelineStep;
const result = { steps: [timelineStep("a", first("a")), timelineStep("b", slantSide("b"))], models: [part], files: [], parts: [], smallest: 0.05, glued: [] } as unknown as StockTimeline;

describe("a slant", () => {
  it("is told from the angles and rotations of the quarters", () => {
    expect([0, 90, 180, 270, -90, 360].filter(isSlantAngle)).toEqual([]);
    expect([30, -30, 359].every(isSlantAngle)).toBe(true);
    expect(isSlantRotation(slantRotation(30))).toBe(true);
    expect(isSlantRotation([[1, 0, 0], [0, 0, -1], [0, 1, 0]])).toBe(false);
    expect(isSlantRotation([])).toBe(false);
    expect(hasSlantTurn(project)).toBe(true);
    expect(hasSlantTurn({ steps: [{ ...steps[1], suppressed: true }] })).toBe(false);
  });

  it("has a part card that names what was not checked in true words", () => {
    const card = cardOf({ project, result: result }, project, model);
    const text = JSON.stringify(card);
    // Why the side was not checked, which is true of it, apart: of an edge the same words would be untrue here.
    expect(text.replaceAll("the part or the bar as seen from there was not at hand", "")).not.toMatch(UNTRUE);
    expect(text).toContain("Side 2 at 30° · Not checked: the part or the bar as seen from there was not at hand");
    expect(text).toContain("Left between the sides: not worked out at a slant");
    expect(text).toContain("Still joined: not worked out at a slant");
  });

  it("has a card that stands where a slant side has findings", () => {
    const found = { most: 1, at: [1, 2], area: 3, cells: 4 };
    const sides = [{ side: 2, sideName: "side 2", face: null, tied: { ...found, stepId: "b" }, drawn: null, end: { left: found, leftSloped: found, cutInto: found } }] as never;
    const card = cardOf({ project, result: { ...result, models: [{ ...part, sides }] } }, project, model);
    expect(JSON.stringify(card)).not.toMatch(/undefined|NaN| on the /);
  });

  it("is told to an agent in true words", () => {
    const sides = betweenAs(part, project).sides!;
    expect(sides[1]).toMatchObject({ side: 2, angle: 30, says: "not checked: the part or the bar as seen from there was not at hand; what was cut at that slant is not held against it" });
    expect(sides[1]).not.toHaveProperty("face");
    const uncut = betweenAs({ ...part, sides: [{ side: 2, sideName: "side 2", face: null, angle: 30, tied: null, drawn: null }] as never }, project).sides![0];
    expect(uncut.says).toBe("nothing cut into the part is found of this side");

    const told = notCheckedAs(part).notChecked!;
    expect(told).toMatchObject({ onSides: [2], betweenSidesUnsaid: "hasSlant" });
    expect(told.says).toBe("What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand: Side 2.");
    expect(told.betweenSidesSays).toContain("the list turns the bar to a slant");
    expect(notCheckedLine(part)).toBe("what was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand: Side 2; what is left between the sides, what still joins the part and the tabs held are not said: the list turns the bar to a slant");

    const said = describeAgainst(result, project);
    expect(said.againstModels![0].says).toMatch(/^nothing found in what was checked; what was cut with the bar at a slant/);
    expect(describeHeldAt(result, project, 2).heldAtThisPoint![0].says).toBe("not checked against the part: the part or the bar as seen from there was not at hand");
    const last = describeLastStep(result, project, 2).lastStepTook![0];
    expect(last).toMatchObject({ says: "not checked against the part: the part or the bar as seen from there was not at hand" });
    expect(last).not.toHaveProperty("tookOutOfThePart");
  });

  it("says of a list with no slant that cuts while the bar turns what is true of it", () => {
    const turning = { ...part, sides: undefined, notCheckedOn: undefined, notSaid: ["What is left between the sides, what still joins and the tabs held are not said: the list cuts while the bar turns."] };
    expect(notCheckedAs(turning).notChecked!.betweenSidesSays).toBe("What is left between the sides, what still joins and the tabs held are not said: the list cuts while the bar turns.");
    expect(notCheckedLine(turning)).toBe("what is left between the sides, what still joins the part and the tabs held are not said: the list cuts while the bar turns");
    const card = JSON.stringify(cardOf({ project, result: { ...result, models: [turning] } }, project, model));
    expect(card).toContain("the list cuts while the bar turns");
    expect(card).not.toContain("slant");
  });

  it("keeps the edge's words for a side on an edge beside a slant one", () => {
    const mixed = { ...part, notCheckedOn: [2, 3], sides: [...part.sides!, { side: 3, sideName: "side 3", face: "back", tied: null, drawn: null, notChecked: true }] as never };
    expect(notCheckedAs(mixed).notChecked!.says).toContain("so the cuts of Side 3 are not checked");
    expect(notCheckedAs(mixed).notChecked!.says).toContain("was not at hand: Side 2.");
  });

  it("says how the bar lies by the core's words and its size, or neither", () => {
    const rectangular = { ...slantSide("b"), bar: "rectangular" } as StepSide;
    expect(lieSaid(rectangular, [100, 40, 40])).toEqual({ size: { width: 100, depth: 61.96, thickness: 67.32 }, lie: "turned to 30°, between the face first up and the back face" });
    // Asked without the drawing the core has no length: no size is said.
    expect(lieSaid({ ...rectangular, size: [0, 20, 34] }, [100, 40, 40])).not.toHaveProperty("size");
    const turn = sideSaid(steps[1], [first("a"), slantSide("t", { turn: "turned to 30°" })]);
    expect(turn).toMatchObject({ side: 2, turn: "turned to 30°" });
    expect(JSON.stringify(turn)).not.toMatch(/null|"up"|"front"/);
  });

  it("is not taken for the first lie by the page's own working out of the sides", () => {
    const said = [first("a"), slantSide("t"), slantSide("b")];
    expect(sidesNow(said, steps)).toBe(said);
    // Before the core has answered for the new step.
    const worked = sidesNow([first("a"), slantSide("t")], steps);
    expect(worked.map((side) => [side.side, side.face, side.angle])).toEqual([[1, "top", 0], [2, null, 30], [2, null, 30]]);
    expect(worked[2].rotation).toEqual(slantRotation(30));
  });

  it("leaves out the part, the size and the depths the page cannot work out", () => {
    expect(partsAtStep([{ id: 1, triangles: new Float32Array(9), at: [0, 0, 0] }], [slantSide("b")], "b", [100, 40, 40])).toEqual([]);
    expect(boardSize(slantRotation(30), [100, 54.64, 54.64], [100, 40, 40])).toEqual([100, 54.64]);
    expect(boardSize([[1, 0, 0], [0, 0, -1], [0, 1, 0]], [1, 2, 3], [100, 40, 20])).toEqual([100, 20]);
    expect(lieShownKey(slantRotation(30))).not.toBe(lieShownKey(slantRotation(60)));
    expect(axisSizeWords(30, [100, 40, 40])).toBeNull();
    const lines = fileSideLines(slantSide("b"), [first("a"), slantSide("b")], { x: "left", y: "bottom", z: "top" }, 40, [100, 40, 40]);
    expect(lines.depths).toBeNull();
    expect(lines.head).toContain("side 2, turned to 30°");
  });

  it("offers each face the list cut from as a view, the first one too", () => {
    const cut = [timelineStep("a", first("a")), timelineStep("b", slantSide("b"))];
    expect(lookChoices(cut, 2).map((choice) => choice.face)).toEqual(["top"]);
  });

  it("has drawn and part's shapes wait in the core's words", () => {
    const design = { regions: [{ id: 0, outer: [], holes: [] }, { id: 1, outer: [], holes: [], feature: { key: "area@1,1,1" } }] } as never;
    const sides = [first("a"), slantSide("b")];
    const at = (id: number) => stepWaiting({ id: "b", regionIds: [id] } as Step, design, sides, steps)!;
    expect(at(0).detail).toBe("Drawn shapes are not cut with the bar turned to 30° yet: they are cut with it at 0° or at 180°. Move the step to such a side.");
    expect(at(1).detail).toBe("Its shapes are the part's seen from the face first up, and here the bar is turned to 30°: choose the part's shapes seen with the bar turned to 30°, or move the step.");
    expect(stepWaiting({ id: "b", regionIds: [] } as never, design, sides, steps)).toBeNull();
  });
});
