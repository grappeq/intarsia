import { describe, expect, it } from "vitest";
import { EDIT_GREYED, pageFrame, pageNote, pageOf, pagePath } from "./edgeView";

describe("an edge's page", () => {
  // The material 110 wide, 70 deep and 10 thick as it first lay.
  const stock = [110, 70, 10] as const;

  it("is the material as it stands: the front and back edges 110 wide and 10 deep, 70 tall; the left and right 10 wide and 70 deep, 110 tall", () => {
    expect(pageOf("front", stock)).toEqual({ width: 110, depth: 10, thickness: 70 });
    expect(pageOf("back", stock)).toEqual({ width: 110, depth: 10, thickness: 70 });
    expect(pageOf("left", stock)).toEqual({ width: 10, depth: 70, thickness: 110 });
    expect(pageOf("right", stock)).toEqual({ width: 10, depth: 70, thickness: 110 });
  });

  it("is zoomed to fill the width: the frame is the page and a margin of the longer side, so a thin page is wide in it", () => {
    const frame = pageFrame({ width: 110, depth: 10 });
    expect(frame.w).toBeCloseTo(110 * 1.06, 6);
    expect(frame.h).toBeCloseTo(10 + 2 * 3.3, 6);
    expect(frame.w / frame.h).toBeGreaterThan(6);
    expect(frame.x).toBeLessThan(0);
    expect(frame.y).toBeLessThan(0);
  });

  it("draws a shape with Y up on the page as Y down in the picture", () => {
    expect(pagePath([[[10, 3], [15, 3], [15, 8]]], 10)).toBe("M10 7L15 7L15 2Z");
    expect(pagePath([[[0, 0], [1, 0], [1, 1]], [[0.25, 0.25], [0.5, 0.25], [0.5, 0.5]]], 2)).toBe("M0 2L1 2L1 1ZM0.25 1.75L0.5 1.75L0.5 1.5Z");
  });

  it("says in one short line what it is and that drawing comes later, and Edit says why it is greyed", () => {
    expect(pageNote(2, "front")).toBe("Side 2: the front edge, from above as it stands. Drawing here comes later.");
    expect(EDIT_GREYED).toMatch(/comes later/);
  });
});
