import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { SimProblem, TimelineStep } from "../core/types";
import { initial, reducer } from "../state/store";
import { belowTop, goWords, moveFacts } from "./RapidAlert";
import { stopCard } from "./StopMark";
import { mustNotRun, summary, troubled } from "./Timeline";

const move: SimProblem = { line: 455, message: "A rapid move goes through the stock.", kind: "rapid", at: { from: [42.1, 18.35, 5], to: [42.1, 18.35, -1.35], tool: 2, x: 42.1, y: 18.35, stood: -0.4, bit: -1.35 } };
const other: SimProblem = { line: 3, message: "A cut goes below the board.", kind: "bottom" };

describe("the facts of a rapid move", () => {
  it("are its place, how low the bit goes, how high the material stands, how far into it, the tool and the line", () => {
    const facts = moveFacts(move, [{ number: 2, name: "3 mm end mill" } as never]);
    expect(facts.map((f) => [f.label, f.text])).toEqual([
      ["Place", "X 42.10 Y 18.35"],
      ["Bit goes to", "1.35 mm below the top"],
      ["Material stands at", "0.40 mm below the top"],
      ["Into material", "0.95 mm"],
      ["Tool", "T2 · 3 mm end mill"],
      ["Line", "455"],
    ]);
    expect(facts[3].strong).toBe(true);
  });

  it("name a tool the file's tools do not have by its number alone, and a move with no place by its line", () => {
    expect(moveFacts(move, undefined).find((f) => f.label === "Tool")?.text).toBe("T2");
    expect(moveFacts({ ...move, at: undefined }, [])).toEqual([{ label: "Line", text: "455" }]);
  });

  it("say a height above the board's top as above it", () => {
    expect(belowTop(-1.349)).toBe("1.35 mm below the top");
    expect(belowTop(0)).toBe("0.00 mm below the top");
    expect(belowTop(0.5)).toBe("0.50 mm above the top");
  });
});

describe("the button of a cause", () => {
  const groups = [{ key: "13/d", name: "Level D", member: { shape: 13, key: "d" }, label: "D", kind: "level", moves: [], deepest: null }];
  it("names the row it goes to", () => {
    expect(goWords({ text: "x", go: { shape: 13, key: "d" } }, groups)).toBe("Go to From of level D");
  });
  it("is none where the cause has nowhere to go", () => {
    expect(goWords({ text: "x", advice: "Add a Facing." }, groups)).toBeNull();
    expect(goWords({ text: "x", go: { shape: 99 } }, groups)).toBeNull();
  });
});

describe("the card of a file's mark", () => {
  it("says a rapid move through material, how many and over what, and that the file is not to be run", () => {
    expect(stopCard([move, { ...move, line: 460 }], "over levels D and E")).toEqual({ title: "Rapid through material", text: "2 moves, over levels D and E. Do not run this file." });
    expect(stopCard([move], null)).toEqual({ title: "Rapid through material", text: "1 move. Do not run this file." });
  });
  it("says the count and that the file is not to be run where a problem is of another kind", () => {
    expect(stopCard([move, other], "over level D")).toEqual({ title: "2 problems while cutting", text: "Do not run this file." });
    expect(stopCard([other], null)).toEqual({ title: "1 problem while cutting", text: "Do not run this file." });
  });
});

describe("the mark of a step's chip", () => {
  const step = (extra: Partial<TimelineStep>): TimelineStep => ({ problems: [], errors: [], warnings: [], ...extra }) as TimelineStep;
  it("is red where the step has problems or errors, and amber for warnings alone", () => {
    expect(mustNotRun(step({ problems: [other] }))).toBe(true);
    expect(mustNotRun(step({ errors: ["x"] }))).toBe(true);
    expect(mustNotRun(step({ warnings: ["w"] }))).toBe(false);
    expect(troubled(step({ warnings: ["w"] }))).toBe(true);
    expect(troubled(step({}))).toBe(false);
  });
  it("says in its title that the file is not to be run", () => {
    expect(summary(step({ problems: [move, move] }))).toBe("Do not run this file: 2 rapid moves through material");
    expect(summary(step({ problems: [move] }))).toBe("Do not run this file: 1 rapid move through material");
    expect(summary(step({ problems: [move, other] }))).toBe("2 problems while cutting (do not run this file)");
    expect(summary(step({ errors: ["x"] }))).toBe("could not be done");
    expect(summary(step({ problems: [other], warnings: ["w"] }))).toBe("1 problem while cutting (do not run this file), a warning");
  });
});

describe("the move in hand", () => {
  it("is put in hand and counts each time, so that the same move again turns the view to it again", () => {
    const hand = { scope: "tl:a", n: 3, line: 455 };
    const once = reducer(initial, { type: "setRapidHand", hand });
    expect(once.rapidHand).toEqual({ ...hand, tick: 1 });
    expect(reducer(once, { type: "setRapidHand", hand }).rapidHand?.tick).toBe(2);
    expect(reducer(once, { type: "setRapidHand", hand: null }).rapidHand).toBeNull();
  });
});
