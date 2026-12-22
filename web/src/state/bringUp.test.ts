import { describe, expect, it } from "vitest";
import type { Nearest, Step, StepSide, TurnStep } from "../core/types";
import { FIRST_LIE, lieAfter, moved } from "../model/lie";
import { UP_ALREADY, bringUp, comesUp, firstDirection, isSquare, placeFor, refusalWords } from "./bringUp";
import { newTurn } from "./turnPanel";

const nearest = (face: Nearest["face"], degreesOff: number, moves: { about: "x" | "y"; angle: 90 | 180 | 270 }[] | null): Nearest => ({
  face,
  degreesOff,
  turn: moves ? { moves: moves.map((m) => ({ ...m, words: "" })), ends: "" } : null,
});
const turnAt = (id: string, about: "x" | "y" | "z" = "y", angle: 90 | 180 | 270 = 180): Step => ({ ...newTurn([]), id, name: id, task: { type: "turn", about, angle } });
const other = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "pocket" } }) as unknown as Step;
const sideOf = (stepId: string, side: number): StepSide => ({ stepId, side, sideName: `side ${side}`, face: "top", stretch: side - 1, lie: null, rotation: [[1, 0, 0], [0, 1, 0], [0, 0, 1]] });

describe("the direction of a face in the material as it first lay", () => {
  it("is the view's own for the first lie", () => {
    expect(firstDirection(null, [0, -1, 0])).toEqual([0, -1, 0]);
    expect(firstDirection(FIRST_LIE, [0.6, 0, 0.8])).toEqual([0.6, 0, 0.8]);
  });

  it("undoes the lie the view shows: turned over about Y, what looks out to the left in the view looked out to the right at first", () => {
    const over = lieAfter(FIRST_LIE, { about: "y", angle: 180 });
    expect(firstDirection(over, [-1, 0, 0]).map((v) => v + 0)).toEqual([1, 0, 0]);
    expect(firstDirection(over, [0, 0, 1]).map((v) => v + 0)).toEqual([0, 0, -1]);
  });

  it("is a rotation back for every lie: the way a face looks in the material, turned by the lie, is the view's", () => {
    const spun = lieAfter(FIRST_LIE, { about: "z", angle: 90 });
    const there = firstDirection(spun, [0, 1, 0]);
    expect(there.map((v) => v + 0)).toEqual([1, 0, 0]);
  });
});

describe("the refusal of a sloped face", () => {
  it("names how far off the face is and the nearest lie, in the mockup's words", () => {
    expect(refusalWords(nearest("right", 30, []))).toBe("This face is at 30° to the material: no quarter turn brings it up. Nearest: the right edge up, 30° off.");
    expect(refusalWords(nearest("front", 12.5, []))).toBe("This face is at 12.5° to the material: no quarter turn brings it up. Nearest: the front edge up, 12.5° off.");
    expect(refusalWords(nearest("bottom", 44.999, []))).toContain("Nearest: the face first underneath up, 44.999° off.");
    expect(refusalWords(nearest("top", 20, []))).toContain("Nearest: the face first up, 20° off.");
  });

  it("says nothing of a 4th axis or of a slice", () => {
    expect(refusalWords(nearest("left", 30, []))).not.toMatch(/axis|slice/i);
  });

  it("is none for a face square to the material, with a little for rounding", () => {
    expect(refusalWords(nearest("front", 0, []))).toBeNull();
    expect(refusalWords(nearest("front", 0.001, []))).toBeNull();
    expect(isSquare({ degreesOff: 0.06 })).toBe(false);
    expect(comesUp("back")).toBe("the back edge up");
  });
});

describe("where the turn goes", () => {
  const steps = [other("a"), turnAt("t1"), other("b"), turnAt("t2"), other("c")];
  const sides = [sideOf("a", 1), sideOf("t1", 2), sideOf("b", 2), sideOf("t2", 3), sideOf("c", 3)];

  it("is the open turn, lying as it lay before that turn", () => {
    const place = placeFor(steps, sides, "t2", 1);
    expect(place).toEqual({ kind: "edit", stepId: "t2", before: lieAfter(FIRST_LIE, { about: "y", angle: 180 }) });
  });

  it("is a new turn at the end of the side the view shows, else at the end of the list", () => {
    expect(placeFor(steps, sides, null, 2)).toMatchObject({ kind: "new", index: 3 });
    expect(placeFor(steps, sides, "a", 1)).toMatchObject({ kind: "new", index: 1, before: FIRST_LIE });
    expect(placeFor(steps, sides, null, 3)).toMatchObject({ kind: "new", index: 5 });
    expect(placeFor([other("a"), other("b")], [], null, 1)).toEqual({ kind: "new", index: 2, before: FIRST_LIE });
  });
});

describe("the step it makes", () => {
  const steps = [other("a"), turnAt("t1", "z", 90), other("b")];

  it("is a new turn in its place, named by the next number, opened", () => {
    const place = placeFor(steps, [], null, 2);
    const made = bringUp(steps, place, nearest("front", 0, [{ about: "x", angle: 270 }]), "hardwood");
    if (!("steps" in made)) throw new Error("a turn was to be made");
    expect(made.steps.map((s) => s.name)).toEqual(["a", "t1", "b", "Turn 1"]);
    expect(made.steps[3].task).toEqual({ type: "turn", about: "x", angle: 270 });
    expect(made.open).toBe(made.steps[3].id);
  });

  it("is put in the middle of the list where the side ends, and carries on from how the material lies there", () => {
    const place = { kind: "new" as const, index: 1, before: FIRST_LIE };
    const made = bringUp(steps, place, nearest("right", 0, [{ about: "y", angle: 270 }]), "hardwood");
    if (!("steps" in made)) throw new Error("a turn was to be made");
    expect(made.steps.map((s) => s.id)).toEqual(["a", made.open, "t1", "b"]);
  });

  it("sets the open turn, in place, to the turn that brings the face up", () => {
    const made = bringUp(steps, { kind: "edit", stepId: "t1", before: FIRST_LIE }, nearest("back", 0, [{ about: "x", angle: 90 }]), "hardwood");
    if (!("steps" in made)) throw new Error("a turn was to be set");
    expect(made.steps).toHaveLength(3);
    expect((made.steps[1].task as TurnStep)).toMatchObject({ type: "turn", about: "x", angle: 90 });
    expect(made.open).toBe("t1");
  });

  it("makes the open turn a turn of no change where the face is up already, and says so where no turn is open", () => {
    const set = bringUp(steps, { kind: "edit", stepId: "t1", before: FIRST_LIE }, nearest("top", 0, null), "hardwood");
    if (!("steps" in set)) throw new Error("a turn was to be set");
    expect((set.steps[1].task as TurnStep).moves).toEqual([{ about: "z", angle: 90 }, { about: "z", angle: 270 }]);
    expect(bringUp(steps, { kind: "new", index: 3, before: FIRST_LIE }, nearest("top", 0, null), "hardwood")).toEqual({ said: UP_ALREADY });
  });

  it("makes no turn for a sloped face, and says why", () => {
    const refused = bringUp(steps, { kind: "new", index: 3, before: FIRST_LIE }, nearest("right", 30, [{ about: "y", angle: 270 }]), "hardwood");
    expect(refused).toEqual({ said: "This face is at 30° to the material: no quarter turn brings it up. Nearest: the right edge up, 30° off." });
    expect(steps).toHaveLength(3);
  });

  it("writes two moves for a face brought up from a lie that needs them", () => {
    const place = { kind: "new" as const, index: 3, before: moved(FIRST_LIE, { about: "x", angle: 270 }) };
    const made = bringUp(steps, place, nearest("bottom", 0, [{ about: "y", angle: 180 }]), "hardwood");
    if (!("steps" in made)) throw new Error("a turn was to be made");
    expect(made.steps[3].task).toEqual({ type: "turn", about: "y", angle: 180 });
  });
});
