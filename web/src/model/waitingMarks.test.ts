import { describe, expect, it } from "vitest";
import { waitingMark, waitingWhy } from "./waitingMarks";
import type { Waiting } from "./undersideWaits";

const waiting: Waiting = { faces: ["bottom"], sides: [2], line: "Shapes are on side 2", detail: "Its shapes are on side 2. No file until you drag it back or pick shapes of side 1." };

describe("a step that waits, marked", () => {
  it("has a ! with the sentence behind it", () => {
    expect(waitingMark(waiting)).toEqual({ text: "!", title: waiting.detail });
  });

  it("says in Export why there is no file: the first sentence, in lower case", () => {
    expect(waitingWhy(waiting)).toBe("its shapes are on side 2.");
    expect(`Cannot be made: ${waitingWhy(waiting)}`).toBe("Cannot be made: its shapes are on side 2.");
    expect(waitingWhy({ ...waiting, detail: "Its shapes are on sides 1 and 3. No file until you drag it back or pick shapes of side 2." })).toBe("its shapes are on sides 1 and 3.");
  });
});
