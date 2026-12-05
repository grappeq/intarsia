import { describe, expect, it } from "vitest";
import { shiftIntoWindow } from "./inWindow";

describe("a menu kept inside the window", () => {
  it("stays where it opens when it fits", () => {
    expect(shiftIntoWindow(10, 200, 1024)).toBe(0);
    expect(shiftIntoWindow(4, 200, 1024)).toBe(0);
    expect(shiftIntoWindow(820, 200, 1024)).toBe(0);
  });

  it("moves right when it would open past the left edge", () => {
    // The Tools page's Material filter: a 200 px menu under a button at the left of its row.
    expect(shiftIntoWindow(-108, 200, 1024)).toBe(112);
  });

  it("moves left when it would open past the right edge", () => {
    expect(shiftIntoWindow(300, 200, 375)).toBe(-129);
  });

  it("starts the edge's width from the left when it is wider than the window", () => {
    expect(shiftIntoWindow(-50, 400, 320)).toBe(54);
    expect(shiftIntoWindow(30, 400, 320)).toBe(-26);
  });

  it("keeps the edge it is given", () => {
    expect(shiftIntoWindow(-108, 200, 1024, 8)).toBe(116);
  });
});
