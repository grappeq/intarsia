import { describe, expect, it } from "vitest";
import { applied, asLiesMatrix, asLiesNote, asLiesWords, inverted, labelledEnd, laidPlace, laidRect, lyingPlan, offersAsLies, svgMatrix, unlaid, upright, type Matrix } from "./asLies";
import { ALL_LIES, FIRST_LIE, moveRotation, moved, pointLying, sizeLying, standing, type Rot } from "./lie";

const SIZE: [number, number] = [200, 120];
const flat = ALL_LIES.filter((lie) => standing(lie));
const overY = moveRotation({ about: "y", angle: 180 });
const overX = moveRotation({ about: "x", angle: 180 });
const spinLeft = moveRotation({ about: "z", angle: 90 });
const spinHalf = moveRotation({ about: "z", angle: 180 });

describe("the transform of the drawing shown as it lies", () => {
  it("takes a point of the picture where pointLying takes the material, for every lie with a flat face up", () => {
    expect(flat).toHaveLength(8);
    for (const lie of flat) {
      const m = asLiesMatrix(lie, SIZE);
      const [, depth] = lyingPlan(lie, SIZE);
      for (const [x, y] of [[0, 0], [200, 120], [13, 7], [150.5, 99.25], [-20, 130]]) {
        const [X, Y] = pointLying(lie, [200, 120, 18], [x, y, 0]);
        const [px, py] = applied(m, [x, 120 - y]);
        expect(px).toBeCloseTo(X, 9);
        expect(py).toBeCloseTo(depth - Y, 9);
      }
    }
  });

  it("is undone by its inverse", () => {
    for (const lie of flat) {
      const m = asLiesMatrix(lie, SIZE);
      for (const p of [[0, 0], [31, 77], [200, 120]] as [number, number][]) {
        const back = unlaid(m, applied(m, p));
        expect(back[0]).toBeCloseTo(p[0], 9);
        expect(back[1]).toBeCloseTo(p[1], 9);
        expect(applied(inverted(m), applied(m, p))).toEqual(back);
      }
    }
  });

  it("leaves the first lie where it is, and offers no switch for it or for an edge up", () => {
    expect(asLiesMatrix(FIRST_LIE, SIZE)).toEqual([1, 0, 0, 1, 0, 0]);
    expect(offersAsLies(null)).toBe(false);
    expect(offersAsLies(FIRST_LIE)).toBe(false);
    expect(ALL_LIES.filter((lie) => !standing(lie)).every((lie) => !offersAsLies(lie))).toBe(true);
    expect(flat.filter((lie) => offersAsLies(lie))).toHaveLength(7);
    expect(unlaid(null, [3, 4])).toEqual([3, 4]);
  });

  it("swaps width and depth on a quarter spin only", () => {
    expect(lyingPlan(overY, SIZE)).toEqual([200, 120]);
    expect(lyingPlan(spinLeft, SIZE)).toEqual([120, 200]);
    expect(laidRect(asLiesMatrix(spinLeft, SIZE), [0, 0, 200, 120])).toEqual([0, 0, 120, 200]);
  });

  it("lays a box of the material, as the line under the drawing says it", () => {
    const box = { x: 10, y: 20, width: 50, height: 30 };
    expect(laidPlace(overY, SIZE, box)).toEqual({ x: 140, y: 20, width: 50, height: 30 });
    expect(laidPlace(overX, SIZE, box)).toEqual({ x: 10, y: 70, width: 50, height: 30 });
    expect(laidPlace(spinLeft, SIZE, box)).toEqual({ x: 70, y: 10, width: 30, height: 50 });
  });

  it("keeps a text upright and the right way round about its own anchor", () => {
    const times = (p: Matrix, q: Matrix): Matrix => [p[0] * q[0] + p[2] * q[1], p[1] * q[0] + p[3] * q[1], p[0] * q[2] + p[2] * q[3], p[1] * q[2] + p[3] * q[3], p[0] * q[4] + p[2] * q[5] + p[4], p[1] * q[4] + p[3] * q[5] + p[5]];
    for (const lie of flat.filter((lie) => offersAsLies(lie))) {
      const m = asLiesMatrix(lie, SIZE);
      const own = upright(m, [30, 40])!;
      const text = own.slice("matrix(".length, -1).split(" ").map(Number) as unknown as Matrix;
      const whole = times(m, text);
      expect(whole.slice(0, 4).map((v) => v + 0)).toEqual([1, 0, 0, 1]);
      // The anchor goes where the drawing takes it.
      expect(applied(whole, [30, 40])).toEqual(applied(m, [30, 40]));
    }
    expect(upright(null, [30, 40])).toBeUndefined();
    expect(svgMatrix([1, 0, 0, 1, 2, 3])).toBe("matrix(1 0 0 1 2 3)");
  });

  it("stands the side view's label by the end that is on the left", () => {
    const [from, to]: [[number, number], [number, number]] = [[10, 50], [90, 50]];
    expect(labelledEnd(null, from, to)).toEqual(from);
    expect(labelledEnd(asLiesMatrix(overY, SIZE), from, to)).toEqual(to);
    expect(labelledEnd(asLiesMatrix(overX, SIZE), from, to)).toEqual(from);
    // Upright as it lies, the lower end.
    expect(labelledEnd(asLiesMatrix(spinLeft, SIZE), from, to)).toEqual(from);
  });
});

describe("the note's words", () => {
  const words = (lie: Rot) => asLiesWords(lie);
  it("say what the lie does to the drawing", () => {
    expect(words(overY)).toBe("left and right are swapped");
    expect(words(overX)).toBe("front and back are swapped");
    expect(words(spinHalf)).toBe("turned half round");
    expect(words(spinLeft)).toBe("turned a quarter round");
    expect(words(moveRotation({ about: "z", angle: 270 }))).toBe("turned a quarter round");
    expect(words(moved(overY, { about: "z", angle: 90 }))).toBe("turned over and a quarter round");
    expect(words(moved(overX, { about: "z", angle: 90 }))).toBe("turned over and a quarter round");
    // Turned over about Y and spun half round is the turn over about X.
    expect(words(moved(overY, { about: "z", angle: 180 }))).toBe("front and back are swapped");
  });

  it("names the side", () => {
    expect(asLiesNote(2, overY)).toBe("As it lies for side 2: left and right are swapped.");
  });

  it("covers every lie the switch is offered for", () => {
    for (const lie of flat.filter((lie) => offersAsLies(lie))) expect(words(lie)).not.toBe("");
    expect(sizeLying(spinLeft, [200, 120, 18])).toEqual([120, 200, 18]);
  });
});
