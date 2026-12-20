import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { sidesCache } from "../state/sidesCache";
import { sidesKey } from "../state/turn";
import { bottomShapes, pocket, project, topShapes, turn } from "./testParts";
import { heldFor, sidesWords, SIDES_NOT_KNOWN, stepWaiting, waitingOf } from "./undersideWaits";
import { missingFor } from "../state/model";

const side = (stepId: string, n: number, face: StepSide["face"]): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: [] });
const all = [...topShapes(), ...bottomShapes()];
// Shapes 0 to 2 are of the face first up, 3 to 5 of the underside.
const sides = [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom"), side("t2", 3, "top"), side("c", 3, "top")];

describe("a step that holds shapes of a face not up where it stands", () => {
  const design = project([], all).design!;

  it("waits, and says which side has them up, in a line and in a sentence", () => {
    const waiting = stepWaiting({ id: "a", regionIds: [3] }, design, sides)!;
    expect(waiting.faces).toEqual(["bottom"]);
    expect(waiting.sides).toEqual([2]);
    expect(waiting.line).toBe("Shapes are on side 2");
    expect(waiting.detail).toBe("Its shapes are on side 2. No file until you drag it back or pick shapes of side 1.");
  });

  it("waits for the face first up too, on the side that has the underside up; side 3 after two turns over has side 1's face", () => {
    const waiting = stepWaiting({ id: "b", regionIds: [0] }, design, sides)!;
    expect(waiting.line).toBe("Shapes are on sides 1 and 3");
    expect(waiting.detail).toBe("Its shapes are on sides 1 and 3. No file until you drag it back or pick shapes of side 2.");
    expect(stepWaiting({ id: "c", regionIds: [0, 1] }, design, sides)).toBeNull();
    expect(stepWaiting({ id: "c", regionIds: [3] }, design, sides)!.line).toBe("Shapes are on side 2");
  });

  it("does not wait on the side that has its face up", () => {
    expect(stepWaiting({ id: "b", regionIds: [3, 4] }, design, sides)).toBeNull();
    expect(stepWaiting({ id: "a", regionIds: [0, 1, 2] }, design, sides)).toBeNull();
  });

  it("says that its shapes are underneath where no turn brings them up, and none where the step has no shapes of a part", () => {
    const waiting = stepWaiting({ id: "a", regionIds: [3] }, design, [])!;
    expect(waiting.sides).toEqual([]);
    expect(waiting.line).toBe("Shapes are underneath");
    expect(waiting.detail).toBe("Its shapes are underneath, and no turn brings them up. No file until a turn over stands before it or you pick shapes of side 1.");
    expect(stepWaiting({ id: "a", regionIds: [] }, design, sides)).toBeNull();
    expect(stepWaiting({ id: "a", regionIds: [3] }, null, sides)).toBeNull();
    // A drawn shape has no face.
    expect(stepWaiting({ id: "a", regionIds: [99] }, design, sides)).toBeNull();
  });

  it("is the same for every step of a list with no turn that holds shapes of the face first up", () => {
    expect(stepWaiting({ id: "a", regionIds: [0, 1, 2] }, design, [])).toBeNull();
  });

  it("says sides in words", () => {
    expect(sidesWords([2])).toBe("side 2");
    expect(sidesWords([2, 4])).toBe("sides 2 and 4");
    expect(sidesWords([2, 4, 6])).toBe("sides 2, 4 and 6");
  });
});

describe("waiting where the page says what a step lacks", () => {
  const steps = [pocket("a", [3]), turn(), pocket("b", [3])];
  const p = project(steps, all);

  it("is not known while the list's sides are not, and then the step before the turn waits", () => {
    expect(waitingOf(p, steps[0])).toBeNull();
    sidesCache.ask(p.id, sidesKey(p.steps), async () => [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom")]);
    return Promise.resolve().then(() => {
      expect(waitingOf(p, steps[0])?.line).toBe("Shapes are on side 2");
      expect(waitingOf(p, steps[2])).toBeNull();
    });
  });

  it("holds a build back while the sides are not known, for a step that holds a shape of the underside, and only then", () => {
    const fresh = project([pocket("a", [3]), turn(), pocket("b", [0]), pocket("c", [])], all);
    expect(waitingOf(fresh, fresh.steps[0])).toBeNull();
    expect(heldFor(fresh, fresh.steps[0])?.detail).toBe(SIDES_NOT_KNOWN);
    expect(missingFor(fresh.steps[0], fresh.design, undefined, 12, heldFor(fresh, fresh.steps[0]))).toBe(SIDES_NOT_KNOWN);
    // Shapes of the face first up only, or none, are not held; nor is a list with no turn.
    expect(heldFor(fresh, fresh.steps[2])).toBeNull();
    expect(heldFor(fresh, fresh.steps[3])).toBeNull();
    const plain = project([pocket("a", [3])], all);
    expect(heldFor(plain, plain.steps[0])?.line).toBe("Shapes are underneath");
  });

  it("is what missingFor says first, so that no file is asked of the core", () => {
    const waiting = { detail: "Its shapes are on side 2. No file until you drag it back or pick shapes of side 1." };
    expect(missingFor(steps[0], p.design, undefined, 12, waiting)).toBe(waiting.detail);
    expect(missingFor(steps[0], p.design, undefined, 12, null)).not.toBe(waiting.detail);
    expect(missingFor(steps[0], p.design, undefined, 12)).not.toBe(waiting.detail);
  });
});
