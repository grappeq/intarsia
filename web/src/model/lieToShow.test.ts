import { describe, expect, it } from "vitest";
import { cameraPlan, lieToShow, type CameraKept, type LieShown } from "./turnCamera";

/** The views of one result, one after the other: what is chosen, what has been answered and the step's lie at each. */
function shown(of: object, renders: [chosen: boolean, face: string | null | undefined, step: string][], from: LieShown | null = null): string[] {
  let before = from;
  return renders.map(([chosen, face, step]) => (before = lieToShow(before, of, chosen, face, step)).lie);
}

describe("the lie shown while the stock is looked at from a face", () => {
  const result = {};

  it("stays the face's through the asking at each move along the list", () => {
    expect(
      shown(result, [
        [true, "face", "a"],
        [true, undefined, "b"],
        [true, undefined, "b"],
        [true, "face", "b"],
        [true, undefined, "c"],
        [true, "face", "c"],
      ]),
    ).toEqual(["face", "face", "face", "face", "face", "face"]);
  });

  it("leaves the camera kept where it was through such a move", () => {
    const kept: CameraKept = { position: [1, 2, 3], target: [0, 0, 0], lie: "face" };
    const lies = shown(result, [
      [true, "face", "a"],
      [true, undefined, ""],
      [true, "face", ""],
    ]);
    expect(lies.map((lie) => cameraPlan(kept, lie).kind)).toEqual(["keep", "keep", "keep"]);
  });

  it("waits for the answer when a face is chosen, and when another is", () => {
    expect(
      shown(result, [
        [false, undefined, "a"],
        [true, undefined, "a"],
        [true, "one", "a"],
        [true, undefined, "a"],
        [true, "two", "a"],
      ]),
    ).toEqual(["a", "a", "one", "one", "two"]);
  });

  it("goes to the step's lie at once when no face is chosen", () => {
    expect(
      shown(result, [
        [true, "face", "a"],
        [false, undefined, "a"],
        [false, undefined, "b"],
      ]),
    ).toEqual(["face", "a", "b"]);
  });

  it("falls back to the step's lie where no view of the face is kept", () => {
    expect(
      shown(result, [
        [true, "face", "a"],
        [true, undefined, "b"],
        [true, null, "b"],
      ]),
    ).toEqual(["face", "face", "b"]);
  });

  it("is the step's where nothing was shown before, and never one held over from another result", () => {
    expect(shown(result, [[true, undefined, "a"]])).toEqual(["a"]);
    expect(shown({}, [[true, undefined, "b"]], { of: result, lie: "face" })).toEqual(["b"]);
  });
});
