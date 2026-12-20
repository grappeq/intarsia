import { describe, expect, it } from "vitest";
import type { StepType } from "../core/types";
import { INLAY_TAKES_NO_PART, NOT_BUILT_AFTER_A_TURN, partShapesTaken, TAKES_NO_SHAPES } from "./partShapeKinds";

// The core's own words, read from its source so that the two cannot drift apart.
type Files = { readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const refusals = new URL("../../../crates/inlay-core/src/turn/mod.rs", import.meta.url);

describe("which kinds take a part's shapes", () => {
  it("take them before a turn, but for an inlay, and after one for the five the core builds", () => {
    for (const type of ["pocket", "contour", "drill", "thread", "chamfer"] as StepType[]) {
      expect(partShapesTaken(type, false)).toEqual({ ok: true });
      expect(partShapesTaken(type, true)).toEqual({ ok: true });
    }
    expect(partShapesTaken("facing", false)).toEqual({ ok: true });
  });

  it("refuse facing and sawing off after a turn in the core's words", () => {
    expect(partShapesTaken("facing", true)).toEqual({ ok: false, why: NOT_BUILT_AFTER_A_TURN });
    expect(partShapesTaken("saw", true)).toEqual({ ok: false, why: NOT_BUILT_AFTER_A_TURN });
  });

  it("refuse an inlay with a turn or without, as ever", () => {
    for (const type of ["vcarve", "flat"] as StepType[])
      for (const afterTurn of [false, true]) expect(partShapesTaken(type, afterTurn)).toEqual({ ok: false, why: INLAY_TAKES_NO_PART });
  });

  it("have none for a turn, a glue-up or a sawing before a turn", () => {
    expect(partShapesTaken("turn", false)).toEqual({ ok: false, why: TAKES_NO_SHAPES });
    expect(partShapesTaken("glue", true)).toEqual({ ok: false, why: TAKES_NO_SHAPES });
    expect(partShapesTaken("saw", false)).toEqual({ ok: false, why: TAKES_NO_SHAPES });
  });

  it.skipIf(!existsSync(refusals))("say what the core says", () => {
    expect(readFileSync(refusals, "utf8")).toContain(`"${NOT_BUILT_AFTER_A_TURN}"`);
  });
});
