import { describe, expect, it } from "vitest";
import type { TurnStep } from "../core/types";
import { newStep, DEFAULT_SETUP, stepSummary } from "./model";
import { turnInWords, turnLine, turnWhat } from "./turnLine";
import { turnStep } from "./turn";
import { FIRST_LIE, lieAfter, upOf, type Rot } from "../model/lie";
import { turnLies } from "./turnLies";
import { turnSaid } from "./turn";
import type { StepSide } from "../core/types";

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

// The core's side of a step: where the material lies after it (before it, for a suppressed turn), with the core's words for the turn.
const sideAfter = (lie: Rot, words: string[]) => ({ up: upOf(lie), face: upOf(lie), rotation: lie as number[][], moves: words.map((w) => ({ about: "z" as const, angle: 90 as const, words: w })) });

describe("a turn back to how the material first lay, and a spin on the bed", () => {
  it("says 'as it first lay' where the turn ends in the first lie, and no longer 'face first up again'", () => {
    // Tipped away by the step above (front edge up), then tipped back toward you.
    const back = task({ about: "x", angle: 90 });
    expect(turnLine(back, sideAfter(FIRST_LIE, ["Tip it toward you: the face first up comes up."]))).toBe("By hand, as it first lay");
    expect(turnLine(task({ moves: [{ about: "x", angle: 270 }, { about: "x", angle: 90 }] }), sideAfter(FIRST_LIE, []))).toBe("By hand, as it first lay");
  });

  it("says what a spin did, in the core's words, while the face first up stays up", () => {
    const spun = lieAfter(FIRST_LIE, { about: "z", angle: 90 });
    const side = sideAfter(spun, ["Spin it a quarter left: the left edge comes to the front."]);
    expect(turnLine(task({ about: "z", angle: 90 }), side)).toBe("By hand, spin it a quarter left");
    expect(turnLine(task({ about: "z", angle: 90 }), side)).not.toMatch(/again/);
    // Before the core has said its moves: still not 'face first up again'.
    expect(turnLine(task({ about: "z", angle: 90 }), { ...side, moves: undefined })).toBe("By hand, spun on the bed");
  });

  it("says a spin of the material standing on an edge as a spin too, and a turn of no change as it lay", () => {
    const left = lieAfter(FIRST_LIE, { about: "y", angle: 90 });
    const spun = lieAfter(left, { about: "z", angle: 90 });
    expect(turnLine(task({ about: "z", angle: 90 }), sideAfter(spun, ["Spin it a quarter left: the left edge comes to the front."]))).toBe("By hand, spin it a quarter left");
    expect(turnLine(task({ moves: [{ about: "x", angle: 90 }, { about: "x", angle: 270 }] }), sideAfter(left, []))).toBe("By hand, as it lay");
  });

  it("keeps a turn over's own words, and a turn that ends underneath up", () => {
    const over = lieAfter(FIRST_LIE, { about: "y", angle: 180 });
    expect(turnLine(task({ about: "y", angle: 180 }), sideAfter(over, []))).toBe("By hand, about Y");
    expect(turnLine(task({ about: "x", angle: 180 }), sideAfter(lieAfter(FIRST_LIE, { about: "x", angle: 180 }), []))).toBe("By hand, about X");
    expect(turnLine(task({ about: "x", angle: 180 }), sideAfter(FIRST_LIE, []))).toBe("By hand, about X");
  });
});

describe("a turn that is suppressed", () => {
  // The core gives a suppressed turn the lie before it: here the material lies as it first lay, and the turn would stand it on its left edge.
  const standOnLeft = task({ about: "y", angle: 90 });
  const before = FIRST_LIE;
  const said = { ...sideAfter(before, ["Roll it right: the left edge comes up."]), ends: "Up: the left edge. At the front: the front edge." };

  it("says in the list where it would take the material, from the lie before it", () => {
    expect(upOf(lieAfter(before, standOnLeft))).toBe("left");
    expect(turnLine(standOnLeft, said, true)).toBe("By hand, left edge up");
    expect(stepSummary({ ...turnStep([]), task: { type: "turn", ...standOnLeft }, suppressed: true }, null, said as never)).toBe("By hand, left edge up");
    // And not 'face first up again', which is what the unchanged lie says.
    expect(turnLine(standOnLeft, said, true)).not.toMatch(/again|first up/);
  });

  it("composes with the lie of the step above it, whatever that is", () => {
    const above = lieAfter(FIRST_LIE, { about: "y", angle: 90 }); // the left edge is up
    const toBack = task({ about: "x", angle: 270 });
    const lies = turnLies(toBack, { rotation: above as number[][] }, true)!;
    expect(lies.before).toEqual(above);
    expect(lies.after).toEqual(lieAfter(above, toBack));
    // The core says of this one: "Up: the front edge. At the front: the right edge."
    expect(turnLine(toBack, sideAfter(above, []), true)).toBe("By hand, front edge up");
    // A suppressed turn that would bring the material back to the first lie says so.
    expect(turnLine(task({ about: "y", angle: 270 }), sideAfter(above, []), true)).toBe("By hand, as it first lay");
  });

  it("is a turn that counts as the core's lie says, when it is not suppressed", () => {
    const after = lieAfter(FIRST_LIE, standOnLeft);
    const lies = turnLies(standOnLeft, { rotation: after as number[][] }, false)!;
    expect(lies.before).toEqual(FIRST_LIE);
    expect(lies.after).toEqual(after);
    expect(turnLine(standOnLeft, sideAfter(after, []), false)).toBe("By hand, left edge up");
  });

  it("is said in the core's words, from the right lie before it, for a turn over of a suppressed turn too", () => {
    const side = { stepId: "t", side: 1, sideName: "side 1", face: "top", up: "top", front: "front", stretch: 0, lie: null, rotation: FIRST_LIE as number[][], moves: [{ about: "y", angle: 90, words: "Roll it right: the left edge comes up." }] } as unknown as StepSide;
    expect(turnSaid({ type: "turn", ...standOnLeft }, side, true)).toBe("Roll it right: the left edge comes up.");
    // A turn over about Y, suppressed, from the first lie: the sentence it always had.
    expect(turnSaid({ type: "turn", about: "y", angle: 180 }, side, true)).toMatch(/^Turned over about Y/);
  });
});
