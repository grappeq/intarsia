import { describe, expect, it } from "vitest";
import { partsBox, shownNote, viewDistance } from "./shown";

/** One triangle with corners at these points. */
const triangle = (...points: [number, number, number][]) => new Float32Array(points.flat());

describe("what the 3D look has in view", () => {
  it("is the stock when no part is shown, or the parts lie inside it", () => {
    expect(partsBox([200, 150, 18], [])).toEqual([[0, 0, 0], [200, 150, 18]]);
    const inside = { triangles: triangle([0, 0, 0], [80, 0, 0], [80, 60, 12]), at: [20, 30, 2] as [number, number, number] };
    expect(partsBox([200, 150, 18], [inside])).toEqual([[0, 0, 0], [200, 150, 18]]);
  });

  it("is larger by a part that reaches out of the stock, where the part lies", () => {
    // Past the left edge, past the back, and higher than the stock is thick.
    const out = { triangles: triangle([0, 0, 0], [80, 0, 0], [80, 60, 12]), at: [-10, 100, 10] as [number, number, number] };
    expect(partsBox([200, 150, 18], [out])).toEqual([[-10, 0, 0], [200, 160, 22]]);
  });

  it("takes every part, and passes over numbers past the last whole point", () => {
    const a = { triangles: triangle([0, 0, 0], [10, 0, 0], [10, 10, 0]), at: [250, 0, 0] as [number, number, number] };
    const b = { triangles: new Float32Array([0, 0, 0, 5, 5, 30, 999]), at: [0, 0, 0] as [number, number, number] };
    expect(partsBox([200, 150, 18], [a, b])).toEqual([[0, 0, 0], [260, 150, 30]]);
  });
});

describe("how far the camera stands", () => {
  it("has all of the box in view, a tall one as well as a wide one", () => {
    // From top to bottom the camera sees 35 degrees. A ball round the box must fit in that, so the distance is more than the
    // ball's radius over the sine of half the angle.
    const half = (35 * Math.PI) / 360;
    for (const spans of [[200, 150, 18], [20, 20, 200], [1, 1, 1], [300, 10, 10]] as [number, number, number][]) {
      const radius = Math.hypot(...spans) / 2;
      const distance = viewDistance(spans, 35, 1.5);
      expect(distance, String(spans)).toBeGreaterThan(radius / Math.sin(half));
      expect(distance, String(spans)).toBeLessThan((radius / Math.sin(half)) * 1.2);
    }
    // A part standing 200 high on a small stock is not looked at from inside it.
    expect(viewDistance([20, 20, 200], 35, 1.5)).toBeGreaterThan(200);
  });

  it("is further in a view that is narrower than it is high", () => {
    expect(viewDistance([200, 150, 18], 35, 0.5)).toBeGreaterThan(viewDistance([200, 150, 18], 35, 1.5));
    expect(viewDistance([200, 150, 18], 35, 3)).toBe(viewDistance([200, 150, 18], 35, 1.5));
    expect(Number.isFinite(viewDistance([200, 150, 18], 35, 0))).toBe(true);
  });
});

describe("what is said under the 3D look", () => {
  it("is nothing when every part is shown, and that it is reading while the first parts are read", () => {
    expect(shownNote(2, 2, 0)).toBe("");
    expect(shownNote(0, 0, 0)).toBe("");
    expect(shownNote(2, 0, 2)).toBe("Reading…");
    // Some shown and one still being read: what is shown says enough.
    expect(shownNote(2, 1, 1)).toBe("");
  });

  it("is how many parts cannot be shown, which is not said of those still being read", () => {
    expect(shownNote(1, 0, 0)).toBe("The part cannot be shown.");
    expect(shownNote(3, 0, 0)).toBe("No part can be shown.");
    expect(shownNote(3, 1, 0)).toBe("2 of 3 parts cannot be shown.");
    expect(shownNote(3, 1, 1)).toBe("1 of 3 parts cannot be shown.");
  });
});
