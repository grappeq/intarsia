import { describe, expect, it } from "vitest";
import type { TurnStep } from "../core/types";
import { newStep, DEFAULT_SETUP, stepSummary } from "./model";
import { turnInWords, turnLine, turnWhat } from "./turnLine";
import { turnStep } from "./turn";

const task = (fields: Record<string, unknown>) => fields as Pick<TurnStep, "about" | "angle" | "moves">;

describe("the line of a turn in the list", () => {
  it("says the line a turn over is about, as it always did", () => {
    expect(turnLine(task({ about: "y", angle: 180 }))).toBe("By hand, about Y");
    expect(turnLine(task({ about: "x", angle: 180 }))).toBe("By hand, about X");
    expect(stepSummary(turnStep([], "x"))).toBe("By hand, about X");
    // Whatever the core says of the side, a turn over is a turn over.
    expect(turnLine(task({ about: "y", angle: 180 }), { up: "bottom", face: "bottom" })).toBe("By hand, about Y");
  });

  it("says where any other turn ends up, in the core's name for the face", () => {
    expect(turnLine(task({ about: "x", angle: 270 }), { up: "front", face: "front" })).toBe("By hand, front edge up");
    expect(turnLine(task({ about: "y", angle: 270 }), { up: "right", face: "right" })).toBe("By hand, right edge up");
    expect(turnLine(task({ moves: [{ about: "y", angle: 180 }, { about: "z", angle: 90 }] }), { up: "bottom", face: "bottom" })).toBe("By hand, face first underneath up");
    expect(turnLine(task({ about: "z", angle: 90 }), { up: "top", face: "top" })).toBe("By hand, face first up again");
    expect(stepSummary({ ...newStep("pocket", [0], [], DEFAULT_SETUP), task: { type: "turn", about: "x", angle: 90 } }, null, { up: "back", face: "back" })).toBe("By hand, back edge up");
  });

  it("falls back on the face when the core says no up, and on no more than 'By hand' when it has said nothing", () => {
    expect(turnLine(task({ about: "x", angle: 90 }), { up: undefined, face: "back" })).toBe("By hand, back edge up");
    expect(turnLine(task({ about: "x", angle: 90 }))).toBe("By hand");
    expect(turnWhat(task({ about: "z", angle: 90 }))).toBeNull();
  });
});

describe("a turn told to an agent", () => {
  it("is the core's words where it has said them, a turn over's own where it has not, and no more than that for any other", () => {
    expect(turnInWords(task({ about: "x", angle: 270 }), { turn: "turned a quarter about X: the edge at the front comes up" })).toBe("turned a quarter about X: the edge at the front comes up");
    expect(turnInWords(task({ about: "y", angle: 180 }))).toBe("turned over about Y");
    expect(turnInWords(task({ about: "z", angle: 90 }))).toBe("turned by hand");
  });
});
