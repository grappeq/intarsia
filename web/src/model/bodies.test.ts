import { describe, expect, it } from "vitest";
import type { PlacedModel } from "../core/types";
import { modelBox } from "../state/arrange";
import { areStarts, bodyCount, bodyOffset, bodyRange, bodySize, rangeOf } from "./bodies";
import { ofBody } from "./place";
import type { ReadPart } from "./reader";

/** One triangle that spans a box from `low` to `high`: enough to give the box its size. */
const spanning = (low: [number, number, number], high: [number, number, number]) => [...low, high[0], low[1], low[2], ...high];

/**
 * A part of three bodies: a plate 80 by 60 by 12 at the origin (two triangles), a pin 10 by 10 by 30 beside it (one), and a strip
 * 40 by 5 by 2 above (one).
 */
const three: ReadPart = {
  triangles: new Float32Array([...spanning([0, 0, 0], [80, 60, 12]), ...spanning([0, 0, 0], [80, 60, 12]), ...spanning([100, 0, 0], [110, 10, 30]), ...spanning([0, 70, 0], [40, 75, 2])]),
  size: [110, 75, 30],
  bodies: 3,
  kinds: {},
  starts: [0, 2, 3],
};
const one: ReadPart = { triangles: new Float32Array(spanning([0, 0, 0], [80, 60, 12])), size: [80, 60, 12], bodies: 1, kinds: {} };

describe("the bodies of a part", () => {
  it("are those the reader told apart, or one", () => {
    expect(bodyCount(three)).toBe(3);
    expect(bodyCount(one)).toBe(1);
    expect(bodyCount({ starts: [0] })).toBe(1);
  });

  it("have their triangles from where each begins to where the next does, and all of them for no body", () => {
    expect(bodyRange(three, undefined)).toBeNull();
    expect([bodyRange(three, 0), bodyRange(three, 1), bodyRange(three, 2)]).toEqual([[0, 2], [2, 3], [3, 4]]);
    // The one body of a file is all of it.
    expect(bodyRange(one, 0)).toBeNull();
    expect(bodyRange(one, undefined)).toBeNull();
  });

  it("are not there past the last, below the first, or by a number that is no count", () => {
    expect(() => bodyRange(three, 3)).toThrow("3 bodies, counted from 0, and no body 3");
    expect(() => bodyRange(three, -1)).toThrow("no body -1");
    expect(() => bodyRange(three, 1.5)).toThrow("no body 1.5");
    expect(() => bodyRange(one, 1)).toThrow("one body");
  });

  it("have each the size of the box round their own triangles", () => {
    expect(bodySize(three, undefined)).toEqual([110, 75, 30]);
    expect(bodySize(three, 0)).toEqual([80, 60, 12]);
    expect(bodySize(three, 1)).toEqual([10, 10, 30]);
    expect(bodySize(three, 2)).toEqual([40, 5, 2]);
    expect(bodySize(one, 0)).toEqual([80, 60, 12]);
    // A body the reader found nothing of has no size.
    expect(bodySize({ ...three, starts: [0, 2, 2] }, 1)).toEqual([0, 0, 0]);
  });

  it("begin at whole triangles, the first at 0, each later than the one before and within the part", () => {
    expect(areStarts([0, 2, 3], 4)).toBe(true);
    expect(areStarts([0], 4)).toBe(true);
    // Two that begin at the same triangle, or one that begins where the part ends: a body with nothing in it.
    for (const bad of [[], [1, 2], [0, 3, 2], [0, 2, 2], [0, 4], [0, 5], [0, 1.5], [0, "1"], "0,1", null, undefined]) expect(areStarts(bad, 4), JSON.stringify(bad)).toBe(false);
  });

  it("are asked about by a view of their own triangles, which is refused for what is not within the part", () => {
    const numbers = Float32Array.from({ length: 36 }, (_, i) => i);
    expect(rangeOf(numbers, null)).toBe(numbers);
    const second = rangeOf(numbers, [1, 3]);
    expect([second.length, second[0], second[17]]).toEqual([18, 9, 26]);
    // A view, not a copy: megabytes are not doubled for a question.
    expect(second.buffer).toBe(numbers.buffer);
    expect(rangeOf(numbers, [4, 4]).length).toBe(0);
    for (const bad of [[0, 5], [-1, 2], [3, 2], [0.5, 2], [0, NaN]] as [number, number][]) expect(() => rangeOf(numbers, bad), String(bad)).toThrow("no such triangles");
  });
});

describe("where a body lies among the others", () => {
  it("is from the corner of the box round all of them, as the part stands", () => {
    expect(bodyOffset(three, undefined, "+z")).toEqual([0, 0]);
    expect(bodyOffset(three, 0, "+z")).toEqual([0, 0]);
    // The pin is 100 to the right of the plate's corner; the strip 70 behind it.
    expect(bodyOffset(three, 1, "+z")).toEqual([100, 0]);
    expect(bodyOffset(three, 2, "+z")).toEqual([0, 70]);
    expect(bodyOffset(one, 0, "+z")).toEqual([0, 0]);
  });

  it("is turned with the part", () => {
    const near = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 1e-9);
    // A quarter turn: the box round all of them is then 75 by 110, and the pin, which was at its right end in front, is at its
    // right end at the back.
    expect(near(bodyOffset(three, 1, "+z", 90), [65, 100])).toBe(true);
    // Half a turn: at the left, at the back.
    expect(near(bodyOffset(three, 1, "+z", 180), [0, 65])).toBe(true);
  });

  it("is as the part stands with another side up", () => {
    // Turned over about the file's x axis, what was in front is at the back: the pin, 10 deep in a box 75 deep, is 65 from the front.
    expect(bodyOffset(three, 1, "-z")).toEqual([100, 65]);
    // With the file's y up, the box round all is 110 by 30 as seen from above, and the pin fills its depth.
    expect(bodyOffset(three, 1, "+y")).toEqual([100, 0]);
  });
});

describe("a placed part made to be of one body, or of all", () => {
  const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "a".repeat(64), name: "three.step", up: "+z", at: [10, 10], size: [110, 75, 30], ...extra });

  it("has that body's size as it stands, and the body where it lay among the others", () => {
    const pin = ofBody(part(), 1, three);
    expect([pin.body, pin.size, pin.at]).toEqual([1, [10, 10, 30], [110, 10]]);
    const strip = ofBody(part(), 2, three);
    expect([strip.size, strip.at]).toEqual([[40, 5, 2], [10, 80]]);
    // Stood on its side, the size is said as it stands.
    expect(ofBody(part({ up: "+x", size: [30, 75, 110] }), 1, three).size).toEqual([30, 10, 10]);
  });

  it("goes from one body to another, and back to all of them, without the bodies moving", () => {
    const pin = ofBody(part(), 1, three);
    // From the pin to the strip: where the strip lay when the part was of all.
    expect(ofBody(pin, 2, three)).toEqual(ofBody(part(), 2, three));
    // And to all again: where it was, and no body written.
    const all = ofBody(pin, undefined, three);
    expect(all).toEqual(part());
    expect("body" in all).toBe(false);
    // Turned, too.
    const turned = part({ turn: 90, at: [50, 20] });
    const back = ofBody(ofBody(turned, 1, three), undefined, three);
    expect(Math.abs(back.at[0] - 50) < 1e-6 && Math.abs(back.at[1] - 20) < 1e-6).toBe(true);
    // The box round the turned pin lies inside the box round all of the turned part.
    const [x0, y0, x1, y1] = modelBox(ofBody(turned, 1, three));
    const [X0, Y0, X1, Y1] = modelBox(turned);
    expect(x0 >= X0 - 1e-6 && y0 >= Y0 - 1e-6 && x1 <= X1 + 1e-6 && y1 <= Y1 + 1e-6).toBe(true);
  });

  it("is of all of a file that has one body, whether that body is named or not", () => {
    const whole: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "one.step", up: "+z", at: [10, 10], size: [80, 60, 12] };
    expect(ofBody(whole, 0, one)).toBe(whole);
    expect("body" in ofBody({ ...whole, body: 0 }, 0, one)).toBe(false);
    expect(() => ofBody(whole, 1, one)).toThrow("one body");
  });

  it("is refused for a body that has nothing in it, which would be a part without a size", () => {
    // As a part kept by an older reader might be: two bodies that begin at the same triangle.
    const hollow = { ...three, starts: [0, 2, 2] };
    expect(() => ofBody(part(), 1, hollow)).toThrow("nothing in it");
    // A body as flat as a sheet has no height either.
    const flat = { ...three, triangles: new Float32Array([...three.triangles.slice(0, 18), ...spanning([100, 0, 5], [110, 10, 5]), ...three.triangles.slice(27)]) };
    expect(() => ofBody(part(), 1, flat)).toThrow("nothing in it");
  });

  it("is the same part when it is of that body already, and is refused for a body the file does not have", () => {
    const pin = part({ body: 1, size: [10, 10, 30] });
    expect(ofBody(pin, 1, three)).toBe(pin);
    const all = part();
    expect(ofBody(all, undefined, three)).toBe(all);
    expect(() => ofBody(all, 7, three)).toThrow("no body 7");
  });
});
