import { describe, expect, it } from "vitest";
import { keptShown, partsBox, shownKey, shownNote, shownOf, viewDistance } from "./shown";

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

describe("the parts that can be shown", () => {
  const mesh = (...numbers: number[]) => ({ outlines: new Float32Array(numbers) });
  const models = [
    { id: 1, at: [20, 30] as [number, number] },
    { id: 2, at: [5, 5] as [number, number], lift: 2.5 },
    { id: 3, at: [0, 0] as [number, number] },
    { id: 4, at: [0, 0] as [number, number] },
  ];

  it("are those whose triangles are known, each where it lies and as far up as it is lifted", () => {
    const known = new Map<number, ReturnType<typeof mesh> | { missing: true } | { failed: string }>([
      [1, mesh(1, 2, 3)],
      [2, mesh(4, 5, 6)],
      [3, { missing: true }],
    ]);
    const { parts, reading } = shownOf(models, (id) => known.get(id));
    expect(parts.map((part) => [Array.from(part.triangles), part.at])).toEqual([
      [[1, 2, 3], [20, 30, 0]],
      [[4, 5, 6], [5, 5, 2.5]],
    ]);
    // The fourth is still being worked out; the third cannot be had, and is not waited for.
    expect(reading).toBe(1);
    expect(shownOf([], () => undefined)).toEqual({ parts: [], reading: 0 });
  });

  it("make another scene when a part moves, is lifted, or has other triangles, and the same when nothing changed", () => {
    const a = { id: 1, triangles: new Float32Array([1, 2, 3, 4, 5, 6, 7, 8, 9]), at: [20, 30, 0] as [number, number, number] };
    const key = shownKey([a]);
    expect(shownKey([{ ...a, triangles: new Float32Array(a.triangles) }])).toBe(key);
    expect(shownKey([{ ...a, at: [21, 30, 0] }])).not.toBe(key);
    expect(shownKey([{ ...a, at: [20, 30, 1] }])).not.toBe(key);
    // Turned over, the same number of numbers, and others.
    expect(shownKey([{ ...a, triangles: new Float32Array([1, -2, -3, 4, -5, -6, 7, -8, -9]) }])).not.toBe(key);
    expect(shownKey([{ ...a, id: 2 }])).not.toBe(key);
    expect(shownKey([a, a])).not.toBe(key);
    expect(shownKey([])).toBe("");
  });
});

describe("what a 3D view goes on showing", () => {
  const a = { id: 1, triangles: new Float32Array([1, 2, 3, 4, 5, 6, 7, 8, 9]), at: [20, 30, 0] as [number, number, number] };
  const moved = { ...a, at: [25, 30, 0] as [number, number, number] };
  const nothing = { parts: [], key: "" };

  it("is the same list for as long as nothing of it changes, and another when a part moves", () => {
    const first = keptShown(nothing, [a], 0);
    expect(first.parts).toEqual([a]);
    // Drawn again with the parts as they were, in a list made anew: the list kept is the one handed on.
    expect(keptShown(first, [{ ...a }], 0)).toBe(first);
    const second = keptShown(first, [moved], 0);
    expect(second).not.toBe(first);
    expect(second.parts).toEqual([moved]);
    // With no part at all, the empty list it began with.
    expect(keptShown(nothing, [], 0)).toBe(nothing);
  });

  it("stays as it was while a part is being worked out, so that the part does not blink out", () => {
    const first = keptShown(nothing, [a], 0);
    // The part was turned: its triangles are not there yet.
    expect(keptShown(first, [], 1)).toBe(first);
    // They are: the new ones are shown.
    const turned = { id: 1, triangles: new Float32Array([1, -2, -3, 4, -5, -6, 7, -8, -9]), at: a.at };
    expect(keptShown(first, [turned], 0).parts).toEqual([turned]);
  });

  it("shows what there is at once when nothing is shown yet, and nothing when the last part is gone", () => {
    // Two parts, one read and one still being read: the one that is there is shown.
    expect(keptShown(nothing, [a], 1).parts).toEqual([a]);
    const first = keptShown(nothing, [a], 0);
    expect(keptShown(first, [], 0).parts).toEqual([]);
  });
});

describe("two tilts whose triangles begin and end alike", () => {
  it("are told apart by how the part stands", () => {
    const model = { id: 1, fingerprint: "a".repeat(64), up: "+z" as const, at: [0, 0] as [number, number] };
    const triangles = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0]);
    const of = (tilt: [number, number]) => shownKey(shownOf([{ ...model, tilt }], () => ({ outlines: triangles })).parts);
    expect(of([30, 0])).not.toBe(of([30, 45]));
  });
});
