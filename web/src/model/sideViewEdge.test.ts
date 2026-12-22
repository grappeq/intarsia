// The line of the side view for a shape of an edge runs across that edge's page, not across the drawing.
import { describe, expect, it } from "vitest";
import type { Design } from "../core/types";
import { lineFor } from "./sideView";

const square = (x0: number, y0: number, x1: number, y1: number) => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
/** Shapes of the front edge's page (70 x 12 of a 70 x 50 x 12 material), of the left edge's (50 x 12) and of the drawing's (70 x 50). */
const design = {
  width: 70,
  height: 50,
  scale: 1,
  regions: [
    { id: 1, outer: square(10, 2, 30, 6), holes: [], feature: { model: 1, key: "front:hole:1" } },
    { id: 2, outer: square(2, 10, 4, 40), holes: [], feature: { model: 1, key: "left:hole:1" } },
    { id: 3, outer: square(10, 2, 30, 6), holes: [], feature: { model: 1, key: "hole:1" } },
  ],
} as unknown as Design;
const stock = { width: 70, height: 50 };

describe("the line of the side view", () => {
  it("runs across the page the shape is kept on", () => {
    // Wider than tall: along Y, over the height of the page.
    expect(lineFor(design, { shape: 1 }, stock, 12)).toMatchObject({ from: [20, 12], to: [20, 0], length: 12 });
    // Taller than wide: along X, over its width, on the left edge page, 12 x 50.
    expect(lineFor(design, { shape: 2 }, stock, 12)).toMatchObject({ from: [0, 25], to: [12, 25], length: 12 });
    expect(lineFor(design, { shape: 3 }, stock, 12)).toMatchObject({ length: 50 });
  });
});
