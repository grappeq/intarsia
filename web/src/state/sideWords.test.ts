import { describe, expect, it } from "vitest";
import type { Step, StepSide } from "../core/types";
import { fileSideLines } from "./exportSide";
import { DEFAULT_ORIGIN } from "./origin";
import { fileSide, headingSize, lieHeading, onEdge, sizeFact, sizeHeading } from "./sideWords";
import { sideHeadings, tailHeading, turnStep } from "./turn";
import { FIRST_LIE, lieAfter } from "../model/lie";

const STOOD = lieAfter(FIRST_LIE, { about: "x", angle: 270 });
const CORE_STOOD = "stood on an edge: the front edge up, the face first underneath now at the front";
const rotationOf = (lie: readonly (readonly number[])[]): number[][] => lie.map((row) => [...row]);
const side = (stepId: string, n: number, stretch: number, extra: Partial<StepSide> = {}): StepSide => ({
  stepId,
  side: n,
  sideName: `side ${n}`,
  face: "top",
  stretch,
  lie: null,
  rotation: rotationOf(FIRST_LIE),
  ...extra,
});
const edge = (stepId: string, n: number): StepSide => side(stepId, n, 1, { face: "front", up: "front", front: "bottom", lie: CORE_STOOD, rotation: rotationOf(STOOD), size: [110, 10, 70] });
const step = (id: string): Step => ({ ...turnStep([]), id, name: id });

describe("how a side lies, in a heading", () => {
  it("is as before for the first lie and for a turn over", () => {
    expect(lieHeading(null, false)).toBe("as laid down");
    expect(lieHeading("turned over about Y: the left edge is now on the right", false)).toBe("turned over about Y");
    expect(lieHeading("spun on the bed: the face first up still up, the left edge now at the front", false)).toBe("spun on the bed");
  });

  it("is the core's words of where an edge side ends up, shortened, for a side on an edge", () => {
    expect(lieHeading(CORE_STOOD, true)).toBe("front edge up, face first underneath at the front");
    expect(lieHeading("stood on an edge: the back edge up, the face first up now at the front", true)).toBe("back edge up, face first up at the front");
  });

  it("knows a side on an edge by its rotation: neither face up", () => {
    expect(onEdge(edge("a", 2))).toBe(true);
    expect(onEdge(side("a", 1, 0))).toBe(false);
    expect(onEdge(undefined)).toBe(false);
  });

  it("says the size as it lies: tall with an edge up", () => {
    expect(sizeHeading([110, 10, 70], STOOD)).toBe("110 × 10, 70 tall");
    expect(sizeHeading([110, 70, 10], FIRST_LIE)).toBe("110 × 70, 10 thick");
    expect(sizeFact([110, 10, 70], STOOD)).toBe("110 wide, 10 deep, 70 mm tall");
    expect(headingSize(edge("a", 2), STOOD)).toBe("110 × 10, 70 tall");
    expect(headingSize(side("a", 2, 1, { size: [110, 70, 10] }), FIRST_LIE)).toBeNull();
    expect(headingSize({ ...edge("a", 2), size: undefined }, STOOD)).toBeNull();
  });
});

describe("the headings of a list with a side on an edge", () => {
  const steps = [step("a"), step("t"), step("b")];
  it("says the lie and the size as it lies in the heading of the side on an edge, and the first side as it always did", () => {
    const sides = [side("a", 1, 0), edge("t", 2), edge("b", 2)];
    const heads = sideHeadings(steps, sides, "bottom left, top face");
    expect(heads[0]).toEqual({ side: 1, name: "Side 1", lie: "as laid down", size: null, origin: "bottom left, top face" });
    expect(heads[1]).toBeNull();
    expect(heads[2]).toEqual({ side: 2, name: "Side 2", lie: "front edge up, face first underneath at the front", size: "110 × 10, 70 tall", origin: "bottom left, top face" });
  });

  it("says it for a side nothing is in yet, after a turn that is last", () => {
    const sides = [side("a", 1, 0), edge("t", 2)];
    const tail = tailHeading([step("a"), step("t")], sides, "o");
    expect(tail).toMatchObject({ name: "Side 2", lie: "front edge up, face first underneath at the front", size: "110 × 10, 70 tall" });
  });

  it("leaves a turn over's heading with no size", () => {
    const over = [side("a", 1, 0), side("t", 2, 1, { face: "bottom", lie: "turned over about Y: the left edge is now on the right", rotation: [[-1, 0, 0], [0, 1, 0], [0, 0, -1]], size: [110, 70, 10] }), side("b", 2, 1, { face: "bottom", lie: "turned over about Y: the left edge is now on the right", rotation: [[-1, 0, 0], [0, 1, 0], [0, 0, -1]], size: [110, 70, 10] })];
    expect(sideHeadings(steps, over, "o")[2]).toMatchObject({ lie: "turned over about Y", size: null });
  });
});

describe("a file's side in Export", () => {
  it("says the edge up for a side on an edge: side 2 · front edge up", () => {
    expect(fileSide(edge("t", 2))).toBe("side 2 · front edge up");
    expect(fileSide({ ...edge("t", 3), up: "left", face: "left" })).toBe("side 3 · left edge up");
  });

  it("says a turn over as it did", () => {
    expect(fileSide(side("t", 2, 1, { face: "bottom", lie: "turned over about Y: the left edge is now on the right", rotation: [[-1, 0, 0], [0, 1, 0], [0, 0, -1]] }))).toBe("side 2, turned over about Y");
    expect(fileSide(side("t", 3, 2))).toBe("side 3");
  });

  it("puts it in the line under the file, with depths counting on the height it stands", () => {
    const sides = [side("a", 1, 0), edge("t", 2)];
    const lines = fileSideLines(sides[1], sides, DEFAULT_ORIGIN, 10);
    expect(lines.head).toBe("· side 2 · front edge up · origin bottom left, top face");
    expect(lines.depths).toBe("· depths count on material 70 mm tall");
    expect(fileSideLines(sides[0], sides, DEFAULT_ORIGIN, 10).head).toBe("· side 1 · origin bottom left, top face");
  });
});

describe("the stock's own size, where the core was asked without the drawing", () => {
  it("is what a heading, the panel and the Export line use: the core's size may be 0 wide and 0 deep", () => {
    const unsized = { ...edge("t", 2), size: [0, 0, 70] as [number, number, number] };
    expect(headingSize(unsized, STOOD, [110, 70, 10])).toBe("110 × 10, 70 tall");
    expect(headingSize(unsized, STOOD)).toBe("0 × 0, 70 tall");
    expect(headingSize(unsized, STOOD, [0, 0, 10])).toBe("0 × 0, 70 tall");
    const sides = [side("a", 1, 0), unsized];
    expect(fileSideLines(sides[1], sides, DEFAULT_ORIGIN, 10, [110, 70, 10]).depths).toBe("· depths count on material 70 mm tall");
    const tail = tailHeading([step("a"), step("t")], sides, "o", [110, 70, 10]);
    expect(tail).toMatchObject({ size: "110 × 10, 70 tall" });
  });
});
