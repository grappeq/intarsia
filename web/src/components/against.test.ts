import { describe, expect, it } from "vitest";
import { AGAINST_BITS } from "../model/maps";
import { AGAINST_COLOURS, FULL_AT, MAX_DISPLAY, WEAKEST, againstColour, againstText, blendHex, cellAt, displayStep, fullAt, kindOfDifference, legendEntries, legendRamp, PART_COLOUR, PART_COLOUR_COMPARING, legendScale, legendSteps, saidSmallest, strength, thinAgainst, type AgainstKind } from "./against";

const { onPart, sloped, drawn, tied } = AGAINST_BITS;
const SMALLEST = 0.05;

describe("the colour of a difference", () => {
  it("is blue for wood left on a level face, violet on a sloped or curved one", () => {
    expect(againstColour(0.3, onPart, SMALLEST)).toMatchObject({ kind: "left", colour: AGAINST_COLOURS.left });
    expect(againstColour(0.3, onPart | sloped, SMALLEST)).toMatchObject({ kind: "sloped", colour: AGAINST_COLOURS.sloped });
  });

  it("is a fault's for a cut by a step tied to the model, and for one no step is known for", () => {
    expect(againstColour(-0.2, onPart | tied, SMALLEST)).toMatchObject({ kind: "fault", colour: AGAINST_COLOURS.fault });
    expect(againstColour(-0.2, onPart, SMALLEST)).toMatchObject({ kind: "fault" });
    // A byte that is missing is a cut no step is known for.
    expect(againstColour(-0.2, undefined, SMALLEST)).toMatchObject({ kind: "fault" });
  });

  it("is a colour of its own for a cut by a drawn step, which a tied step's cut overrides", () => {
    expect(againstColour(-0.2, onPart | drawn, SMALLEST)).toMatchObject({ kind: "drawn", colour: AGAINST_COLOURS.drawn });
    expect(againstColour(-0.2, onPart | drawn | tied, SMALLEST)).toMatchObject({ kind: "fault" });
  });

  it("goes by the sign: a cut on a sloped face is a cut, wood left with a step's bit is wood left", () => {
    expect(againstColour(-0.2, onPart | sloped, SMALLEST)).toMatchObject({ kind: "fault" });
    expect(againstColour(-0.2, onPart | sloped | drawn, SMALLEST)).toMatchObject({ kind: "drawn" });
    expect(againstColour(0.2, onPart | drawn | tied, SMALLEST)).toMatchObject({ kind: "left" });
  });

  it("is four colours that differ", () => {
    expect(new Set(Object.values(AGAINST_COLOURS)).size).toBe(4);
    expect(legendEntries().map((e) => e.colour)).toEqual([AGAINST_COLOURS.left, AGAINST_COLOURS.sloped, AGAINST_COLOURS.fault, AGAINST_COLOURS.drawn]);
  });

  it("is none where nothing is said: NaN, nothing, a missing number", () => {
    expect(againstColour(NaN, onPart, SMALLEST)).toBeNull();
    expect(againstColour(0, onPart, SMALLEST)).toBeNull();
    expect(againstColour(undefined, undefined, SMALLEST)).toBeNull();
    expect(kindOfDifference(NaN)).toBeNull();
  });

  it("is stronger with more, from the weakest at the smallest to the full at 0.5 mm, and stays there beyond", () => {
    const at = (size: number) => againstColour(size, onPart, SMALLEST)!.mix;
    expect(WEAKEST).toBeGreaterThanOrEqual(0.6);
    expect(at(SMALLEST)).toBeCloseTo(WEAKEST, 6);
    expect(at(0.1)).toBeGreaterThan(at(SMALLEST));
    expect(at(0.3)).toBeGreaterThan(at(0.1));
    expect(at(0.5)).toBeCloseTo(1, 6);
    expect(at(0.9)).toBe(1);
    expect(at(40)).toBe(1);
    // A cut by the same size is as strong.
    expect(againstColour(-0.3, onPart, SMALLEST)!.mix).toBeCloseTo(at(0.3), 9);
    // Under the smallest, from rounding, is the weakest and not less.
    expect(at(0.04)).toBeCloseTo(WEAKEST, 6);
  });

  it("takes the full strength twice as far as a smallest that is large", () => {
    expect(fullAt(0.05)).toBe(FULL_AT);
    expect(fullAt(0.2)).toBe(FULL_AT);
    expect(fullAt(0.4)).toBeCloseTo(0.8, 9);
    expect(strength(0.4, 0.4)).toBeCloseTo(WEAKEST, 9);
    expect(strength(0.8, 0.4)).toBeCloseTo(1, 9);
  });
});

describe("the legend", () => {
  it("has the numbers of the scale: the smallest said, and where the colour is full", () => {
    expect(legendSteps(0.05)).toEqual([0.05, 0.5]);
    expect(legendSteps(0.01)).toEqual([0.01, 0.5]);
    expect(legendSteps(0.4)).toEqual([0.4, 0.8]);
    expect(legendScale(0.05)).toBe("0.05 to 0.5 mm");
    expect(legendScale(0.4)).toBe("0.4 to 0.8 mm");
  });

  it("has a word or two for each colour", () => {
    expect(legendEntries().map((e) => e.label)).toEqual(["Wood left", "Wood left on slopes", "Cut into the part", "Cut as drawn"]);
  });
});

describe("thinning the difference for the screen", () => {
  const nan = NaN;

  it("is the map itself at a step of one", () => {
    const diff = Float32Array.from([nan, 0.3, -0.2, nan]);
    const kinds = Uint8Array.from([0, onPart, onPart | drawn, 0]);
    const map = thinAgainst(diff, kinds, 2, 2, 1)!;
    expect([map.dx, map.dy, map.step]).toEqual([2, 2, 1]);
    expect(Array.from(map.diff).map((d) => (Number.isNaN(d) ? "nan" : d.toFixed(2)))).toEqual(["nan", "0.30", "-0.20", "nan"]);
    expect(Array.from(map.bits)).toEqual([0, onPart, onPart | drawn, 0]);
  });

  it("takes the worst of a block: a cut into a part wins over wood left, then the larger", () => {
    // One block of 2 x 2.
    const pick = (values: number[], bytes: number[]) => {
      const map = thinAgainst(Float32Array.from(values), Uint8Array.from(bytes), 2, 2, 2)!;
      return [map.diff[0], map.bits[0]];
    };
    expect(pick([0.3, 0.9, nan, 0.1], [onPart, onPart | sloped, 0, onPart])).toEqual([Math.fround(0.9), onPart | sloped]);
    // A small cut beats a large amount of wood left.
    expect(pick([0.3, 0.9, -0.06, 0.1], [onPart, onPart | sloped, onPart | drawn, onPart])).toEqual([Math.fround(-0.06), onPart | drawn]);
    // The deeper of two faults, with its byte; the deeper cut by a drawn step does not beat them.
    expect(pick([-0.1, -0.4, -0.2, 0.9], [onPart | tied, onPart | drawn, onPart, onPart])).toEqual([Math.fround(-0.2), onPart]);
    // The first of the same size is kept.
    expect(pick([0.3, 0.3, nan, nan], [onPart, onPart | sloped, 0, 0])).toEqual([Math.fround(0.3), onPart]);
  });

  it("thins as the heights are: blocks of the step from the corner, the edge blocks smaller", () => {
    // 5 x 3 grid at a step of 2: 3 x 2 blocks.
    const diff = new Float32Array(15).fill(nan);
    const kinds = new Uint8Array(15);
    diff[5 * 1 + 0] = 0.2; // x 0, y 1: the block (0, 0)
    kinds[5 * 1 + 0] = onPart;
    diff[2 * 5 + 4] = -0.7; // x 4, y 2: the block (2, 1), an edge block of one cell
    kinds[2 * 5 + 4] = onPart | tied;
    const map = thinAgainst(diff, kinds, 5, 3, 2)!;
    expect([map.dx, map.dy]).toEqual([3, 2]);
    expect(map.diff[0]).toBeCloseTo(0.2, 6);
    expect(map.diff[1]).toBeNaN();
    expect(map.diff[1 * 3 + 0]).toBeNaN();
    expect(map.diff[1 * 3 + 2]).toBeCloseTo(-0.7, 6);
    expect(map.bits[1 * 3 + 2]).toBe(onPart | tied);
  });

  it("keeps that a block is on a part where nothing is said there, and none where it is not", () => {
    const diff = Float32Array.from([nan, nan, nan, nan]);
    const map = thinAgainst(diff, Uint8Array.from([0, onPart, 0, 0]), 2, 2, 2)!;
    expect(map.diff[0]).toBeNaN();
    expect(map.bits[0]).toBe(onPart);
    expect(thinAgainst(diff, Uint8Array.from([0, 0, 0, 0]), 2, 2, 2)!.bits[0]).toBe(0);
  });

  it("does without the bytes, and gives no map for a difference that is missing, empty or short", () => {
    const map = thinAgainst(Float32Array.from([nan, -0.1, 0.2, nan]), undefined, 2, 2, 1)!;
    expect(Array.from(map.bits)).toEqual([0, 0, 0, 0]);
    expect(againstColour(map.diff[1], map.bits[1], SMALLEST)).toMatchObject({ kind: "fault" });
    expect(thinAgainst(undefined, undefined, 2, 2, 1)).toBeNull();
    expect(thinAgainst(new Float32Array(0), new Uint8Array(0), 2, 2, 1)).toBeNull();
    expect(thinAgainst(new Float32Array(3), undefined, 2, 2, 1)).toBeNull();
    // Bytes shorter than the grid are taken as none for the rest.
    expect(Array.from(thinAgainst(Float32Array.from([0.2, 0.2, 0.2, 0.2]), Uint8Array.from([onPart]), 2, 2, 1)!.bits)).toEqual([onPart, 0, 0, 0]);
  });

  it("is made of a large grid with the cut in a block found whole", () => {
    const [nx, ny] = [1200, 900];
    const diff = new Float32Array(nx * ny).fill(nan);
    const kinds = new Uint8Array(nx * ny);
    diff[451 * nx + 801] = -0.25;
    kinds[451 * nx + 801] = onPart | drawn;
    const map = thinAgainst(diff, kinds, nx, ny, 2)!;
    expect([map.dx, map.dy]).toEqual([600, 450]);
    expect(map.diff[225 * 600 + 400]).toBeCloseTo(-0.25, 6);
    expect(map.diff.filter((d) => !Number.isNaN(d)).length).toBe(1);
  });
});

describe("the number under the pointer", () => {
  // 4 x 2 cells of 1 mm, thinned to 2 x 1 blocks of 2 mm.
  const diff = Float32Array.from([0.3, nan(), nan(), nan(), nan(), nan(), nan(), -0.2]);
  const kinds = Uint8Array.from([onPart, onPart, 0, 0, 0, 0, onPart | drawn, onPart | drawn]);
  const map = thinAgainst(diff, kinds, 4, 2, 2)!;

  function nan() {
    return NaN;
  }

  it("finds the block of the point, by the cell size the map's cells are of", () => {
    expect(cellAt(map, 1, 0.5, 1.5)).toMatchObject({ diff: Math.fround(0.3), bits: onPart });
    expect(cellAt(map, 1, 3.9, 0.1)).toMatchObject({ diff: Math.fround(-0.2), bits: onPart | drawn });
    expect(cellAt(map, 0.5, 1.9, 0.4)).toMatchObject({ diff: Math.fround(-0.2) });
  });

  it("is the edge's block just past it and just before it, and none for what is not a number", () => {
    expect(cellAt(map, 1, -0.2, 0)).toMatchObject({ diff: Math.fround(0.3) });
    expect(cellAt(map, 1, 4.0001, 2.5)).toMatchObject({ diff: Math.fround(-0.2) });
    expect(cellAt(map, 1, NaN, 0)).toBeNull();
    expect(cellAt(map, 0, 1, 1)).toBeNull();
  });

  it("says what is left and what is cut into, with two decimals", () => {
    expect(againstText({ diff: 0.3, bits: onPart })).toBe("wood left 0.30 mm");
    expect(againstText({ diff: -0.2, bits: onPart | tied })).toBe("cut into the part 0.20 mm");
    expect(againstText({ diff: -0.2, bits: onPart })).toBe("cut into the part 0.20 mm");
    expect(againstText({ diff: 0.05, bits: onPart })).toBe("wood left 0.05 mm");
  });

  it("says where it is on a slope, and what step a cut is by when it is a drawn one", () => {
    expect(againstText({ diff: 1.234, bits: onPart | sloped })).toBe("wood left on slopes 1.23 mm");
    expect(againstText({ diff: -0.2, bits: onPart | drawn })).toBe("cut as drawn 0.20 mm");
  });

  it("says nothing off the parts, and that there is no difference on a part where none is said", () => {
    expect(againstText(null)).toBeNull();
    expect(againstText({ diff: NaN, bits: 0 })).toBeNull();
    expect(againstText({ diff: NaN, bits: onPart })).toBe("no difference");
    expect(againstText(cellAt(map, 1, 1.5, 0.5))).toBe("wood left 0.30 mm");
    expect(againstText(cellAt(map, 1, 3, 1))).toBe("cut as drawn 0.20 mm");
  });
});

// Colour distances, in CIE Lab (D65) as the difference of two colours, `ΔE` = the straight distance between them. A ΔE of 2 to 3
// is the least a person sees; the colours are held to far more than that, on the wood as the view draws it.
const linear = (hex: string) => [1, 3, 5].map((i) => {
  const c = parseInt(hex.slice(i, i + 2), 16) / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
});
function lab([r, g, b]: number[]): number[] {
  const [x, y, z] = [(0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047, 0.2126 * r + 0.7152 * g + 0.0722 * b, (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883];
  const f = (t: number) => (t > 216 / 24389 ? Math.cbrt(t) : ((24389 / 27) * t + 16) / 116);
  return [116 * f(y) - 16, 500 * (f(x) - f(y)), 200 * (f(y) - f(z))];
}
const distance = (a: number[], b: number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
/** What a vertex of wood comes to with the colour at a strength: the blend in linear light, as the scene does it. */
const seen = (wood: string, kind: AgainstKind, mix: number) => lab(linear(blendHex(wood, AGAINST_COLOURS[kind], mix)));

describe("the colours as they are seen", () => {
  const WOOD = "#dcbd8e";
  // The deepest the view draws the wood: 0.45 of it in linear light, the darkest of its cut surfaces.
  const deepest = lab(linear(WOOD).map((c) => c * 0.45));
  const kinds = Object.keys(AGAINST_COLOURS) as AgainstKind[];
  const strengths = [WEAKEST, 1];

  it("stand out from the wood and from the deepest of it, at the weakest and at the full strength, by a ΔE of 30", () => {
    for (const kind of kinds) {
      for (const mix of strengths) {
        const colour = seen(WOOD, kind, mix);
        expect(distance(colour, lab(linear(WOOD))), `${kind} ${mix} on the wood`).toBeGreaterThanOrEqual(30);
        expect(distance(colour, deepest), `${kind} ${mix} on the deepest`).toBeGreaterThanOrEqual(30);
      }
    }
  });

  it("stand out from each other, at any two strengths, by a ΔE of 20", () => {
    for (const a of kinds) {
      for (const b of kinds) {
        if (a >= b) continue;
        for (const ma of strengths) {
          for (const mb of strengths) {
            expect(distance(seen(WOOD, a, ma), seen(WOOD, b, mb)), `${a} ${ma} against ${b} ${mb}`).toBeGreaterThanOrEqual(20);
          }
        }
      }
    }
  });

  it("differ in lightness as well as in hue where a colour could be taken for another: the yellow from the red, the violet from the blue", () => {
    for (const mix of strengths) {
      expect(Math.abs(seen(WOOD, "drawn", mix)[0] - seen(WOOD, "fault", mix)[0]), "yellow and red").toBeGreaterThanOrEqual(15);
      expect(Math.abs(seen(WOOD, "sloped", mix)[0] - seen(WOOD, "left", mix)[0]), "violet and blue").toBeGreaterThanOrEqual(8);
    }
  });

  it("is a blend that is the wood at none and the colour at all", () => {
    expect(blendHex(WOOD, "#1450c0", 0)).toBe(WOOD);
    expect(blendHex(WOOD, "#1450c0", 1)).toBe("#1450c0");
  });
});

describe("a smallest that is not a number to go by", () => {
  it("is taken as 0.05 where it is missing, null, not a number, zero or negative, in every function that takes it", () => {
    for (const bad of [undefined, null, NaN, 0, -1, Infinity, "0.1" as unknown as number]) {
      expect(saidSmallest(bad), String(bad)).toBe(0.05);
      expect(legendSteps(bad as number), String(bad)).toEqual([0.05, 0.5]);
      expect(legendScale(bad as number), String(bad)).toBe("0.05 to 0.5 mm");
      expect(fullAt(bad as number), String(bad)).toBe(0.5);
      expect(strength(0.05, bad as number), String(bad)).toBeCloseTo(WEAKEST, 9);
      expect(againstColour(0.3, onPart, bad as number), String(bad)).toMatchObject({ kind: "left", mix: strength(0.3, 0.05) });
    }
    expect(saidSmallest(0.2)).toBe(0.2);
  });
});

describe("the legend's ramp", () => {
  it("is a neutral grey, light at the smallest difference and dark at the full strength: a scale and no colour of a kind", () => {
    const ramp = legendRamp();
    const grey = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
    for (const end of [ramp.from, ramp.to]) {
      const [r, g, b] = grey(end);
      expect(r === g && g === b, end).toBe(true);
    }
    expect(grey(ramp.from)[0]).toBeGreaterThan(grey(ramp.to)[0]);
    expect(Object.values(AGAINST_COLOURS)).not.toContain(ramp.to);
  });

  it("has the part seen through the wood in a neutral grey while the difference is in colour, so as not to be taken for the blue of wood left", () => {
    expect(PART_COLOUR_COMPARING).toBe("#8c8c8c");
    expect(PART_COLOUR).not.toBe(PART_COLOUR_COMPARING);
    expect(PART_COLOUR_COMPARING).not.toBe(AGAINST_COLOURS.left);
  });
});

describe("a difference too small to show in two decimals", () => {
  it("is said as under 0.01 mm, and not as 0.00", () => {
    expect(againstText({ diff: 0.004, bits: onPart })).toBe("wood left under 0.01 mm");
    expect(againstText({ diff: -0.003, bits: onPart | drawn })).toBe("cut as drawn under 0.01 mm");
    expect(againstText({ diff: -0.004, bits: onPart })).toBe("cut into the part under 0.01 mm");
    expect(againstText({ diff: 0.004, bits: onPart | sloped })).toBe("wood left on slopes under 0.01 mm");
    expect(againstText({ diff: 0.006, bits: onPart })).toBe("wood left 0.01 mm");
  });
});

describe("a fault in a block", () => {
  it("wins over a deeper cut by a drawn step, whatever their depths, then the deeper wins", () => {
    const pick = (values: number[], bytes: number[]) => {
      const map = thinAgainst(Float32Array.from(values), Uint8Array.from(bytes), 2, 2, 2)!;
      return [map.diff[0], map.bits[0]];
    };
    const f = Math.fround;
    expect(pick([-0.9, -0.1, NaN, NaN], [onPart | drawn, onPart | tied, 0, 0])).toEqual([f(-0.1), onPart | tied]);
    expect(pick([-0.1, -0.9, NaN, NaN], [onPart | tied, onPart | drawn, 0, 0])).toEqual([f(-0.1), onPart | tied]);
    // A cut no step is known for is a fault too.
    expect(pick([-0.9, -0.1, NaN, NaN], [onPart | drawn, onPart, 0, 0])).toEqual([f(-0.1), onPart]);
    // Two faults: the deeper. Two drawn: the deeper.
    expect(pick([-0.2, -0.4, NaN, NaN], [onPart | tied, onPart, 0, 0])).toEqual([f(-0.4), onPart]);
    expect(pick([-0.2, -0.4, NaN, NaN], [onPart | drawn, onPart | drawn, 0, 0])).toEqual([f(-0.4), onPart | drawn]);
  });
});

describe("the display step", () => {
  it("is the one the scene and the difference are thinned by: no side over MAX_DISPLAY", () => {
    expect(displayStep(MAX_DISPLAY, 10)).toBe(1);
    expect(displayStep(MAX_DISPLAY + 1, 10)).toBe(2);
    expect(displayStep(100, 1800)).toBe(3);
    expect(displayStep(1801, 100)).toBe(4);
    const [nx, ny] = [1500, 900];
    const step = displayStep(nx, ny);
    const map = thinAgainst(new Float32Array(nx * ny).fill(NaN), undefined, nx, ny, step)!;
    expect(map.step).toBe(step);
    // The scene's grid is the same size as the map's.
    expect([map.dx, map.dy]).toEqual([Math.ceil(nx / step), Math.ceil(ny / step)]);
    expect(Math.max(map.dx, map.dy)).toBeLessThanOrEqual(MAX_DISPLAY);
  });
});
