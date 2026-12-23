import { describe, expect, it } from "vitest";
import type { SectionSizes } from "../state/axisTurnPanel";
import { facingSlantDrawing } from "./facingSlant";

/** A bar 60 × 80: 100 across corner to corner, drawn 136 across. */
const rect: SectionSizes = { bar: "rectangular", width: 60, thickness: 80, swept: 100 };
const round: SectionSizes = { bar: "round", width: 50, thickness: 50, swept: 50 };

describe("the picture of a facing at a slant", () => {
  it("has 0 at the highest corner of the turned section", () => {
    const d = facingSlantDrawing(rect, 30, 0, 0, 5);
    expect(d.surface).toBe(Math.min(...d.section.corners!.map((p) => p[1])));
    expect(d.cut - d.surface).toBeCloseTo(5 * 1.36, 2);
    expect(d.band).toEqual({ top: d.surface, height: d.cut - d.surface });
    expect(d.from).toBeNull();
    expect(d.above).toBeNull();
  });
  it("has 0 at the top of a round bar, whatever the angle", () => {
    expect(facingSlantDrawing(round, 30, 0, 0, 5).surface).toBe(facingSlantDrawing(round, 200, 0, 0, 5).surface);
  });
  it("takes the bar from a start below the surface", () => {
    const d = facingSlantDrawing(rect, 30, 0, 2, 5);
    expect(d.from! - d.surface).toBeCloseTo(2 * 1.36, 2);
    expect(d.band!.top).toBe(d.from);
    expect(d.band!.height).toBeCloseTo(3 * 1.36, 2);
  });
  it("takes nothing of the bar where the cut ends above it", () => {
    const d = facingSlantDrawing(rect, 30, 4, 0, -1);
    expect(d.band).toBeNull();
    expect(d.above! < d.cut && d.cut < d.surface).toBe(true);
  });
  it("holds a level past the bar inside the picture", () => {
    expect(facingSlantDrawing(rect, 30, 0, 0, 1000).cut).toBe(208);
  });
});
