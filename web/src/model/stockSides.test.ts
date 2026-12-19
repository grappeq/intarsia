import { describe, expect, it } from "vitest";
import type { Step, StepSide, TimelineStep } from "../core/types";
import { DEFAULT_SETUP, newStep } from "../state/model";
import { turnStep } from "../state/turn";
import { chipLabels, hasSides, sideSentence } from "./stockSides";

const pocket = (id: string): Step => ({ ...newStep("pocket", [0], [], DEFAULT_SETUP), id, name: id });
const turn = (id: string): Step => ({ ...turnStep([]), id, name: id });
const LIE = "turned over about Y: the left edge is now on the right";
const side = (stepId: string, n: number, stretch: number, lie: string | null = null): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face: n % 2 === 1 ? "top" : "bottom", stretch, lie, rotation: [] });
const done = (stepId: string, s?: StepSide): TimelineStep => ({ stepId, side: s } as TimelineStep);

const list = [pocket("a"), pocket("b"), turn("t"), pocket("c")];
const worked = [done("a", side("a", 1, 0)), done("b", side("b", 1, 0)), done("t", side("t", 2, 1, LIE)), done("c", side("c", 2, 1, LIE))];

describe("the sides among the chips", () => {
  it("label the first chip of each side, the turn staying in the side it ends", () => {
    expect(chipLabels(list, worked)).toEqual(["Side 1", null, null, "Side 2"]);
  });

  it("number a second turn as side 3", () => {
    const more = [...list, turn("u"), pocket("d")];
    const sides = [...worked, done("u", side("u", 3, 2, "turned over about Y and X")), done("d", side("d", 3, 2, "turned over about Y and X"))];
    expect(chipLabels(more, sides)).toEqual(["Side 1", null, null, "Side 2", null, "Side 3"]);
  });

  it("are none for a list with no turn, as it was", () => {
    const plain = [done("a", side("a", 1, 0)), done("b", side("b", 1, 0))];
    expect(hasSides(plain)).toBe(false);
    expect(chipLabels(list.slice(0, 2), plain)).toEqual([null, null]);
  });

  it("are none from a core that does not say the sides, or where a step is not in the project", () => {
    expect(chipLabels(list, list.map((s) => done(s.id)))).toEqual([null, null, null, null]);
    expect(chipLabels(list.slice(0, 3), worked)).toEqual([null, null, null, null]);
  });
});

describe("the side in the status line", () => {
  it("says the side and how the material lies, in the words up to the colon", () => {
    expect(sideSentence(worked, worked[3])).toBe("Side 2, turned over about Y.");
    expect(sideSentence(worked, worked[2])).toBe("Side 2, turned over about Y.");
  });

  it("says only the side where the material lies as laid down", () => {
    expect(sideSentence(worked, worked[0])).toBe("Side 1.");
  });

  it("says nothing for a list with no turn, or a step the core did not place", () => {
    const plain = [done("a", side("a", 1, 0))];
    expect(sideSentence(plain, plain[0])).toBeNull();
    expect(sideSentence(worked, done("z"))).toBeNull();
  });
});
