import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { byHandWords, fileSideLines, listHasTurn } from "./exportSide";
import { DEFAULT_ORIGIN } from "./origin";

const side = (n: number, lie: string | null, stretch = n - 1): StepSide => ({
  stepId: `s${n}`,
  side: n,
  sideName: `side ${n}`,
  face: "top",
  stretch,
  lie,
  rotation: [],
});
const one = side(1, null, 0);
const two = side(2, "turned over about Y: the left edge is now on the right");

describe("fileSideLines", () => {
  it("says only the origin where the list has no turn", () => {
    expect(fileSideLines(undefined, [], DEFAULT_ORIGIN, 12)).toEqual({
      head: "· origin bottom left, top face",
      depths: null,
    });
    expect(fileSideLines(one, [one], DEFAULT_ORIGIN, 12).head).toBe(
      "· origin bottom left, top face",
    );
  });
  it("names side 1 before the first turn", () => {
    expect(fileSideLines(one, [one, two], DEFAULT_ORIGIN, 12)).toEqual({
      head: "· side 1 · origin bottom left, top face",
      depths: null,
    });
  });
  it("names the side and the lie after a turn, and the depths when Z0 is on top", () => {
    expect(fileSideLines(two, [one, two], DEFAULT_ORIGIN, 12)).toEqual({
      head: "· side 2, turned over about Y · origin bottom left, top face",
      depths: "· depths count on material 12 mm thick",
    });
  });
  it("leaves the depths out with Z0 on the bed", () => {
    const origin = { ...DEFAULT_ORIGIN, z: "bed" as const };
    expect(fileSideLines(two, [one, two], origin, 12)).toEqual({
      head: "· side 2, turned over about Y · origin bottom left, bed",
      depths: null,
    });
  });
  it("keeps the number alone when the core gives no words", () => {
    const three = side(3, null);
    expect(fileSideLines(three, [one, three], DEFAULT_ORIGIN, 18.5).head).toBe(
      "· side 3 · origin bottom left, top face",
    );
  });
  it("knows when a turn counts", () => {
    expect(listHasTurn([one])).toBe(false);
    expect(listHasTurn([one, two])).toBe(true);
  });
});

describe("byHandWords", () => {
  it("says the line of a turn", () => {
    expect(byHandWords({ type: "turn", about: "y", angle: 180 })).toBe("by hand, about Y");
    expect(byHandWords({ type: "turn", about: "x", angle: 180 })).toBe("by hand, about X");
    // Any other turn says where the material ends up, from the core's side, and no more than "by hand" before it has.
    expect(byHandWords({ type: "turn", about: "x", angle: 270 }, { up: "front", face: "front" })).toBe("by hand, front edge up");
    expect(byHandWords({ type: "turn", about: "z", angle: 90 })).toBe("by hand");
    expect(byHandWords({ type: "glue" })).toBe("by hand");
  });
});
