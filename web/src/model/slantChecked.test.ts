// A list that turns a bar to a slant, its sides there checked against the part: what the card and an agent are told of them, and
// of every place found at a slant, which is on the page of the bar as it lies turned so and not in the drawing's frame.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { PartChecked, PlacedModel, Project, StepSide, StockTimeline, TimelineStep } from "../core/types";
import { AXIS_SAID } from "../agent/axis";
import { betweenAs, SLANT_MEANING } from "../agent/between";
import { describeAgainst, describeHeldAt, describeLastStep } from "../agent/check";
import { notCheckedAs } from "../agent/notChecked";
import { cardOf } from "./partCard";
import { placeWords } from "./sideLeft";
import { slantRotation } from "./slant";

// The server's copy of the commands is read as a file, not imported: it lies outside `web/`, and the page is also built where only
// `web/` is at hand.
type Files = { readFileSync(path: URL, encoding: "utf8"): string };
const { readFileSync }: Files = await import("node:" + "fs");
const commands: unknown = JSON.parse(readFileSync(new URL("../../../mcp/src/commands.json", import.meta.url), "utf8"));

const side = (stepId: string, number: number, angle: number): StepSide => ({
  stepId,
  side: number,
  sideName: `side ${number}`,
  face: angle === 0 ? "top" : null,
  up: angle === 0 ? "top" : null,
  front: angle === 0 ? "front" : null,
  stretch: number - 1,
  lie: angle === 0 ? null : `turned to ${angle}°`,
  rotation: angle === 0 ? [[1, 0, 0], [0, 1, 0], [0, 0, 1]] : slantRotation(angle),
  size: [100, 62, 67],
  angle,
});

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

const none = { left: null, leftSloped: null, cutInto: null };
const found = { most: 0.3, at: [12, 7] as [number, number], area: 3, cells: 4 };
const slantSide = (change: object = {}) => ({ side: 2, sideName: "side 2", face: null, angle: 30, tied: null, drawn: null, end: none, ...change });
const part = (change: object = {}): PartChecked =>
  ({ model: 1, name: "plate.step", unchecked: null, why: null, cells: 100, end: none, tied: null, drawn: null, sides: [{ side: 1, sideName: "side 1", face: "top", angle: 0, tied: null, drawn: null, end: none }, slantSide()], betweenUnsaid: "hasSlant", ...change }) as unknown as PartChecked;
const step = (stepId: string, at: StepSide, cutInto: typeof found | null = null): TimelineStep =>
  ({ stepId, side: at, tied: true, against: [{ model: 1, held: none, cutInto }], errors: [], warnings: [], suppressed: false, byHand: false, file: 0 }) as unknown as TimelineStep;
const timeline = (one: PartChecked, cutInto: typeof found | null = null): StockTimeline =>
  ({ steps: [step("a", side("a", 1, 0)), step("b", side("b", 2, 30), cutInto)], models: [one], files: [], parts: [], smallest: 0.05, glued: [] }) as unknown as StockTimeline;
const lines = (one: PartChecked) => {
  const result = timeline(one);
  const card = cardOf({ project, result }, project, model);
  return card.state === "checked" ? card.lines : [];
};

const PAGE = "the page of the bar turned to 30°";

describe("a slant side that was checked", () => {
  it("is never said to be unchecked where it is clean", () => {
    const one = part();
    expect(betweenAs(one, project).sides![1].says).toBe("this side is as the part has it");
    expect(JSON.stringify([lines(one), describeAgainst(timeline(one), project).againstModels, describeHeldAt(timeline(one), project, 2), describeLastStep(timeline(one), project, 2)])).not.toMatch(/not checked:|not checked against|"notChecked":true|onSides/i);
    expect(describeHeldAt(timeline(one), project, 2).heldAtThisPoint![0].says).toBe("the stock is as the part has it");
    expect(describeLastStep(timeline(one), project, 2).lastStepTook![0]).toMatchObject({ tookOutOfThePart: null });
  });

  it("says what was found, naming the page of every place for an agent", () => {
    const worst = { ...found, stepId: "b" };
    const one = part({ tied: worst, drawn: worst, cutLoose: { stepId: "b", at: [12, 7], area: 3 }, sides: [slantSide({ tied: worst, drawn: worst, end: { left: found, leftSloped: found, cutInto: found } })] });
    const said = betweenAs(one, project).sides![0];
    expect(said.says).toContain("FAULT: a step of this side tied to the model took up to 0.3 mm");
    expect(said.says).toContain("seen from this side the stock stands up to 0.3 mm below the part");
    for (const place of [said.tookOutByStepTiedToTheModel, said.tookOutByDrawnStep, said.left, said.leftSloped, said.cutInto]) expect(place).toMatchObject({ at: [12, 7], atIsOn: PAGE });
    const whole = describeAgainst(timeline(one, found), project);
    const its = whole.againstModels![0] as Record<string, unknown>;
    for (const place of [its.tookOutByStepTiedToTheModel, its.tookOutByDrawnStep, its.cutLooseByStep]) expect(place).toMatchObject({ atIsOn: PAGE });
    expect(whole.againstMeaning).toContain(SLANT_MEANING);
    expect(describeHeldAt(timeline(one, found), project, 2).heldAtThisPoint![0].cutIntoByThisStep).toMatchObject({ atIsOn: PAGE });
    expect((describeLastStep(timeline(one, found), project, 2).lastStepTook![0] as Record<string, unknown>).tookOutOfThePart).toMatchObject({ atIsOn: PAGE });
  });

  it("says what was found on the card, with the angle beside every place", () => {
    const worst = { ...found, stepId: "b" };
    const one = part({ cutLoose: { stepId: "b", at: [12, 7], area: 3 }, sides: [slantSide({ tied: worst, drawn: worst, end: { left: found, leftSloped: found, cutInto: { ...found, most: 2 } } })] });
    const titles = lines(one).map((line) => line.title ?? "");
    const placed = titles.filter((title) => /X 12\.0 Y 7\.0/.test(title));
    expect(placed).toHaveLength(6);
    for (const title of placed) expect(title).toContain("with the bar turned to 30°");
    expect(titles.join(" ")).not.toContain("face of side 2");
    expect(placeWords([1, 2], null)).toBe(", deepest at X 1.0 Y 2.0 mm with the bar at a slant");
  });

  it("leaves the places of a list with no slant as they were", () => {
    const one = part({ betweenUnsaid: undefined, sides: [{ side: 1, sideName: "side 1", face: "top", tied: null, drawn: null, end: { ...none, left: found } }] });
    expect(betweenAs(one, project).sides![0].left).not.toHaveProperty("atIsOn");
    const result = { ...timeline(one), steps: [step("a", side("a", 1, 0))] };
    expect(describeAgainst(result, project).againstMeaning).not.toContain(SLANT_MEANING);
    expect(placeWords([1, 2], "top")).toBe(", deepest at X 1.0 Y 2.0 mm");
  });
});

describe("a slant side that was not checked", () => {
  const one = part({ notCheckedOn: [2], sides: [slantSide({ notChecked: true, end: undefined })] });

  it("is told so at the step, unless the step is named as cutting in", () => {
    const says = "not checked against the part: the part or the bar as seen from there was not at hand";
    expect(describeHeldAt(timeline(one), project, 2).heldAtThisPoint![0].says).toBe(says);
    expect(describeLastStep(timeline(one), project, 2).lastStepTook![0]).toMatchObject({ says });
    expect(describeHeldAt(timeline(one), project, 1).heldAtThisPoint![0].says).toBe("the stock is as the part has it");
    expect(notCheckedAs(one).notChecked).toMatchObject({ onSides: [2] });
  });
});

describe("what an agent reads of the 4th axis", () => {
  it("says cuts at a slant are checked, in the page's words and the server's", () => {
    for (const text of [AXIS_SAID, commands].map((one) => JSON.stringify(one))) {
      expect(text).not.toMatch(/at a slant is not checked|what is cut there is not checked/);
      expect(text).toContain("checked against a part as it is seen from that angle");
    }
  });
});
