import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { FIRST_VIEW, insertionIndex, newStepSide, pickView, switchSides } from "./pickingFace";
import { pocket, turn } from "./testParts";
import { ARROW_MOVES, moved } from "./lie";

const ROT = { top: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], bottom: [[-1, 0, 0], [0, 1, 0], [0, 0, -1]] };
const side = (stepId: string, n: number, face: "top" | "bottom"): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: ROT[face] });
const steps = [pocket("a", []), turn("t1"), pocket("b", []), pocket("c", [])];
const sides = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom"), side("c", 2, "bottom")];

describe("what the view shows", () => {
  it("is the first side for a list with no turn that counts, whatever is asked", () => {
    expect(pickView([], steps, "b", 2)).toBe(FIRST_VIEW);
    expect(pickView([side("a", 1, "top")], steps, null, 2)).toBe(FIRST_VIEW);
  });

  it("follows the open step: side 2 for a step of side 2, side 1 for one of side 1", () => {
    expect(pickView(sides, steps, "b", null)).toMatchObject({ side: 2, face: "bottom", lie: ROT.bottom });
    expect(pickView(sides, steps, "a", 2)).toMatchObject({ side: 1, face: "top" });
  });

  it("follows the switch while no step is open, or one done by hand", () => {
    expect(pickView(sides, steps, null, 2)).toMatchObject({ side: 2, face: "bottom" });
    expect(pickView(sides, steps, "t1", 2)).toMatchObject({ side: 2 });
    expect(pickView(sides, steps, null, null)).toMatchObject({ side: 1, face: "top" });
    expect(pickView(sides, steps, null, 7)).toMatchObject({ side: 1 });
  });

  it("takes a step the sides do not know yet as lying as the step above it", () => {
    const more = [...steps, pocket("d", [])];
    expect(pickView(sides, more, "d", null)).toMatchObject({ side: 2, face: "bottom" });
  });

  it("shows the first side for a rotation that is no lie, and for a lie with an edge up, which has no page to show yet", () => {
    const mirror = [side("a", 1, "top"), { ...side("b", 2, "bottom"), rotation: [[0, 1, 0], [1, 0, 0], [0, 0, 1]] }];
    expect(pickView(mirror, steps, "b", null)).toBe(FIRST_VIEW);
    const edge = [side("a", 1, "top"), { ...side("b", 2, "front" as never), rotation: [[1, 0, 0], [0, 0, 1], [0, -1, 0]] }];
    expect(pickView(edge, steps, "b", null)).toBe(FIRST_VIEW);
  });

  it("shows a side the material is spun on, as it lies there, the whole rotation", () => {
    // Turned over about Y, then spun a quarter left on the bed: the face first underneath is still up.
    const spun = moved(ROT.bottom, ARROW_MOVES.spinLeft);
    const list = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom"), { ...side("c", 3, "bottom"), rotation: spun.map((row) => [...row]) }];
    expect(pickView(list, steps, "c", null)).toMatchObject({ side: 3, face: "bottom", lie: spun });
  });
});

describe("the switch", () => {
  it("offers the sides once a turn brings the underside up, and none before", () => {
    expect(switchSides(sides)).toEqual([1, 2]);
    expect(switchSides([side("a", 1, "top")])).toEqual([]);
    expect(switchSides([])).toEqual([]);
  });

  it("offers side 1 whether or not a step stands on it: a list that opens with the turn offers both, with the first side shown", () => {
    const opening = [side("t1", 2, "bottom"), side("b", 2, "bottom")];
    const list = [turn("t1"), pocket("b", [])];
    expect(switchSides(opening)).toEqual([1, 2]);
    expect(newStepSide(opening, null)).toBe(1);
    expect(newStepSide(opening, 1)).toBe(1);
    expect(pickView(opening, list, null, 1)).toBe(FIRST_VIEW);
    expect(pickView(opening, list, null, 2)).toMatchObject({ side: 2, face: "bottom" });
    // A new step on side 1 goes before the turn, which ends it.
    expect(insertionIndex(list, opening, 1)).toBe(0);
  });

  it("offers the third side of two turns over too", () => {
    expect(switchSides([...sides, side("t2", 3, "top"), side("d", 3, "top")])).toEqual([1, 2, 3]);
  });

  it("sends a new step to the side it is on, the first where it is on none", () => {
    expect(newStepSide(sides, 2)).toBe(2);
    expect(newStepSide(sides, null)).toBe(1);
    expect(newStepSide(sides, 9)).toBe(1);
    expect(newStepSide([], 2)).toBeNull();
  });
});

describe("where a new step goes", () => {
  it("is before the turn that ends the first side, and at the end for the last", () => {
    expect(insertionIndex(steps, sides, 1)).toBe(1);
    expect(insertionIndex(steps, sides, 2)).toBe(4);
  });

  it("is the end of the list where the sides are not known", () => {
    expect(insertionIndex(steps, [], 1)).toBe(4);
  });

  it("is before the right turn after two", () => {
    const list = [pocket("a", []), turn("t1"), pocket("b", []), turn("t2"), pocket("c", [])];
    const three = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom"), side("t2", 3, "top"), side("c", 3, "top")];
    expect(insertionIndex(list, three, 1)).toBe(1);
    expect(insertionIndex(list, three, 2)).toBe(3);
    expect(insertionIndex(list, three, 3)).toBe(5);
  });
});
