// Where the handles of the Move mode lie.

import { describe, expect, it } from "vitest";
import { moveHandles, type HandleView } from "./moveHandles";
import type { Spot } from "./turnAngles";
import type { V3 } from "./turnRings";

/** Seen from above, a millimetre a pixel, Y up. */
const top = (p: V3): Spot => [p[0], 500 - p[1]];
const view = (more: Partial<HandleView> = {}): HandleView => ({
  ref: [100, 100, 0],
  size: [40, 20, 6],
  share: [0, 0, 1],
  tall: true,
  toEye: [0, 0, 1],
  project: top,
  scale: 1,
  unit: 1,
  inside: [0, 0, 500, 500],
  blocked: [],
  ...more,
});
const spots = (v: HandleView) => moveHandles(v).map((h) => [h.axis, h.spot]);

describe("the handles of a move", () => {
  it("lie outwards from the box, on the side the reference point is, none seen end on", () => {
    // The point at the bottom left: left and down, 60 px past the box's edge, which is where the point is.
    expect(spots(view())).toEqual([["x", [40, 400]], ["y", [100, 460]]]);
    // At the middle: right and up, past the box's far edge.
    expect(spots(view({ share: [0.5, 0.5, 1] }))).toEqual([["x", [180, 400]], ["y", [100, 330]]]);
  });

  it("come nearer where there is no room, then go to the other side", () => {
    // Nothing nearer than 16 px to the edge: 30 px past the box, then 44, fits.
    expect(spots(view({ inside: [50, 0, 500, 500] }))[0]).toEqual(["x", [70, 400]]);
    expect(spots(view({ inside: [40, 0, 500, 500] }))[0]).toEqual(["x", [56, 400]]);
    expect(spots(view({ inside: [60, 0, 500, 500] }))[0]).toEqual(["x", [200, 400]]);
    // Something floats where it would be: the other side, past the box's 40 mm.
    expect(spots(view({ blocked: [[0, 350, 90, 450]] }))[0]).toEqual(["x", [200, 400]]);
  });

  it("come in over the box where neither side of it has room, never out of sight", () => {
    // The box fills the view from side to side.
    const full = view({ ref: [20, 100, 0], size: [460, 20, 6] });
    const x = moveHandles(full)[0];
    expect(x.d).toBe(1);
    expect(x.spot[0]).toBeGreaterThan(400);
    expect(x.spot[0]).toBeLessThanOrEqual(484);
    // Held, it stays by that much of the box.
    expect(moveHandles({ ...full, held: { axis: "x", d: x.d, out: x.out } })[0].spot).toEqual(x.spot);
  });

  it("have Z first upwards, only with a part, and a foreshortened one is pushed out to 30 px", () => {
    // Looked at from the front and a little above: Z up the screen, Y foreshortened.
    const front = (p: V3): Spot => [p[0], 500 - p[2] - 0.1 * p[1]];
    const seen = view({ project: front, toEye: [0, -0.9, 0.436], ref: [100, 100, 100], inside: [0, 0, 600, 600] });
    const all = moveHandles(seen);
    const z = all.find((h) => h.axis === "z")!;
    expect(z.d).toBe(1);
    expect(z.at[2]).toBeGreaterThan(100);
    const y = all.find((h) => h.axis === "y")!;
    const dot = front(seen.ref);
    expect(Math.hypot(y.spot[0] - dot[0], y.spot[1] - dot[1])).toBeGreaterThanOrEqual(30 - 1e-9);
    expect(moveHandles({ ...seen, tall: false }).some((h) => h.axis === "z")).toBe(false);
  });

  it("show the held one alone, on the side it was on", () => {
    const held = moveHandles(view({ held: { axis: "x", d: 1, out: 44 } }));
    expect(held.map((h) => [h.axis, h.d, h.spot])).toEqual([["x", 1, [184, 400]]]);
  });
});
