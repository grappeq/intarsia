// A level now split at its necks, carried by a step to every piece, with what was typed and recorded for it on each.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Step } from "../core/types";
import { newProject, newStep } from "../state/model";
import { stepsWithLevelsCarried } from "./levels";
import { tieOf, withTie } from "./tie";

const setup = newProject().setup;
const pocket = (ids: number[], tie = {}): Step => withTie(newStep("pocket", ids, [], setup), tie);
const pieces = ["old/p@1,1", "old/p@5,5", "old/p@9,9"];

describe("a step's levels carried to the pieces of a floor now split", () => {
  it("holds every piece where it held the whole level, and the other levels as they were", () => {
    const step = pocket([13], { levels: { "13": ["old", "other"] } });
    const [carried] = stepsWithLevelsCarried([step], new Map([[13, new Map([["old", pieces]])]]));
    expect(tieOf(carried)?.levels).toEqual({ "13": [...pieces, "other"] });
  });

  it("copies what was typed for the level, and what was recorded as built, to each piece", () => {
    const step = pocket([13], {
      levels: { "13": ["old"] },
      levelCuts: { "13": { old: { depth: 5 }, other: { start: 1 } } },
      builtLevels: { "13": { old: [0, 5] } },
    });
    const tie = tieOf(stepsWithLevelsCarried([step], new Map([[13, new Map([["old", pieces]])]]))[0]);
    expect(tie?.levelCuts).toEqual({ "13": { "old/p@1,1": { depth: 5 }, "old/p@5,5": { depth: 5 }, "old/p@9,9": { depth: 5 }, other: { start: 1 } } });
    expect(tie?.builtLevels).toEqual({ "13": Object.fromEntries(pieces.map((key) => [key, [0, 5]])) });
  });

  it("keeps a number on a piece only where every old key that comes to it agrees", () => {
    const step = pocket([13], { levelCuts: { "13": { a: { depth: 5 }, b: { depth: 6 } } } });
    const tie = tieOf(stepsWithLevelsCarried([step], new Map([[13, new Map([["a", ["x", "y"]], ["b", ["y"]]])]]))[0]);
    expect(tie?.levelCuts).toEqual({ "13": { x: { depth: 5 } } });
  });

  it("leaves a step with none of it as it was", () => {
    const plain = pocket([11]);
    expect(stepsWithLevelsCarried([plain], new Map([[13, new Map([["old", pieces]])]]))[0]).toBe(plain);
  });
});
