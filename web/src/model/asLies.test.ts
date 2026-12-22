import { describe, expect, it } from "vitest";
import { applied, asLiesMatrix, asLiesNote, asLiesWords, cutLabel, drawnSide, inverted, laidPlace, laidRect, lyingPlan, offersAsLies, originMark, pickedPlace, svgMatrix, unlaid, upright, zoomIn, type Matrix } from "./asLies";
import { ALL_LIES, FIRST_LIE, moveRotation, moved, pointLying, standing, type Rot } from "./lie";
import { FIRST_VIEW, pickView } from "./pickingFace";
import type { Design, Step, StepSide } from "../core/types";
import { bandShapes } from "../state/press";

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

  it("stands the side view's label at the end it starts from, along the line, on the material", () => {
    const at = (m: Matrix | null, from: [number, number], to: [number, number]) => {
      const label = cutLabel(m, from, to, 1);
      return { seen: applied(m, label.at), anchor: label.anchor };
    };
    // Across: from the left as drawn, and from the right where left and right are swapped.
    expect(at(null, [0, 50], [200, 50])).toEqual({ seen: [4, 64], anchor: "start" });
    expect(at(asLiesMatrix(overY, SIZE), [0, 50], [200, 50])).toEqual({ seen: [196, 64], anchor: "end" });
    expect(at(asLiesMatrix(overX, SIZE), [0, 50], [200, 50])).toEqual({ seen: [4, 84], anchor: "start" });
    // Down the material: from the back as drawn; turned over about X its start is at the foot, and the label is over it, not below.
    expect(at(null, [70, 0], [70, 120])).toEqual({ seen: [74, 14], anchor: "start" });
    expect(at(asLiesMatrix(overX, SIZE), [70, 0], [70, 120])).toEqual({ seen: [74, 116], anchor: "start" });
    // Spun a quarter, a line across stands upright.
    expect(at(asLiesMatrix(spinLeft, SIZE), [0, 50], [200, 50])).toEqual({ seen: [54, 196], anchor: "start" });
  });
});

/** A side of the list as the core says it. */
const sideAt = (stepId: string, side: number, lie: Rot, face: "top" | "bottom" = "top"): StepSide =>
  ({ stepId, side, sideName: `side ${side}`, face, stretch: side - 1, lie: null, rotation: lie.map((row) => [...row]) }) as StepSide;
const stepOf = (id: string, type: "pocket" | "turn") => ({ id, name: id, regionIds: [], task: type === "turn" ? { type, about: "z", angle: 90 } : { type } }) as unknown as Step;

describe("the lie the flat drawing is shown by", () => {
  const steps = [stepOf("a", "pocket"), stepOf("t", "turn"), stepOf("b", "pocket")];
  // Turns that only spin the material: no side brings another face than the top up.
  const sides = [sideAt("a", 1, FIRST_LIE), sideAt("t", 2, spinLeft), sideAt("b", 2, spinLeft)];
  const first = { side: 1, lie: null };

  it("is the open step's own in a list whose turns only spin, where nothing else says it", () => {
    expect(pickView(sides, steps, "b", null, false)).toEqual(FIRST_VIEW);
    expect(drawnSide(sides, steps, "b", first)).toEqual({ side: 2, lie: spinLeft });
    expect(offersAsLies(drawnSide(sides, steps, "b", first).lie)).toBe(true);
    // The step on the first side lies as it first lay.
    expect(offersAsLies(drawnSide(sides, steps, "a", first).lie)).toBe(false);
  });

  it("is what is picked for with no step open, a step done by hand, or a step the sides do not know", () => {
    const picked = { side: 2, lie: overY };
    expect(drawnSide(sides, steps, null, picked)).toBe(picked);
    expect(drawnSide(sides, steps, "t", picked)).toBe(picked);
    expect(drawnSide([], steps, "b", first)).toBe(first);
  });

  it("is not taken from a rotation that does not fit the side's face", () => {
    const edge = moveRotation({ about: "x", angle: 90 });
    expect(drawnSide([sideAt("b", 2, edge)], steps, "b", first).lie).toBeNull();
  });
});

describe("what is pointed at and said of the drawing shown as it lies", () => {
  const square = (x: number, y: number, w: number, h: number): [number, number][] => [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
  // Drawn 100 by 60 at scale 2: the material is 200 by 120. The part's shape is in the material's millimetres.
  const design = {
    sourceName: "",
    width: 100,
    height: 60,
    scale: 2,
    mirror: false,
    layers: [],
    models: [{ id: 7 }],
    regions: [
      { id: 1, outer: square(5, 10, 25, 15), holes: [] },
      { id: 2, outer: square(100, 80, 20, 10), holes: [], feature: { model: 7, key: "1", kind: "flat" } },
    ],
  } as unknown as Design;

  it("gives the box of every picked shape, a part's among them", () => {
    expect(pickedPlace(design, [2])).toEqual({ x: 100, y: 80, width: 20, height: 10 });
    expect(pickedPlace(design, [1])).toEqual({ x: 10, y: 20, width: 50, height: 30 });
    expect(pickedPlace(design, [1, 2])).toEqual({ x: 10, y: 20, width: 110, height: 70 });
    expect(pickedPlace(design, [])).toBeNull();
    expect(laidPlace(overY, SIZE, pickedPlace(design, [2])!)).toEqual({ x: 80, y: 80, width: 20, height: 10 });
    // A mirrored drawing: the drawn shape is counted from the other side, the part's is not.
    expect(pickedPlace({ ...design, mirror: true }, [1])).toEqual({ x: 140, y: 20, width: 50, height: 30 });
  });

  it("takes a box pick's corners back into the drawing, mirrored and spun a quarter", () => {
    for (const lie of [overY, spinLeft]) {
      const m = asLiesMatrix(lie, SIZE);
      // The box round the drawn shape as it is seen.
      const [a, b] = [applied(m, [8, 120 - 52]), applied(m, [62, 120 - 18])];
      expect(bandShapes(design, [...unlaid(m, a), ...unlaid(m, b)])).toEqual([1]);
    }
  });

  it("takes a tab's place back onto the board, mirrored and spun a quarter", () => {
    // The point of the board 30 from the left and 20 from the bottom, seen where the material has it.
    for (const [lie, seen] of [[overY, [170, 100]], [spinLeft, [100, 170]]] as [Rot, [number, number]][]) {
      const at = unlaid(asLiesMatrix(lie, SIZE), seen);
      expect([at[0], 120 - at[1]]).toEqual([30, 20]);
    }
  });

  it("puts the origin's mark at the corner of the material as it lies", () => {
    expect(originMark({ x: "left", y: "bottom", z: "top" }, spinLeft, SIZE)).toEqual([0, 200]);
    expect(originMark({ x: "right", y: "top", z: "top" }, spinLeft, SIZE)).toEqual([120, 0]);
    expect(originMark({ x: "middle", y: "top", z: "top" }, spinLeft, SIZE)).toEqual([60, 0]);
    expect(originMark({ x: "right", y: "bottom", z: "top" }, null, SIZE)).toEqual([200, 120]);
  });

  it("keeps a zoom for the frame it was made in", () => {
    const kept = { view: "zoomed", frame: "-1 0 0 1 200 0" };
    // The 3D view and Edit have the drawing as drawn, and back the zoom is there again.
    expect(zoomIn(kept, "")).toBeNull();
    expect(zoomIn(kept, "-1 0 0 1 200 0")).toBe("zoomed");
    expect(zoomIn(null, "")).toBeNull();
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
  });
});
