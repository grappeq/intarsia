import { describe, expect, it } from "vitest";
import { isRinged, placeThickness, ringsOf, sideUpLie, straightDown, thicknessLabel, type JoinedModel, placeLabel } from "./joinedRings";

const board = { width: 120, height: 60 };
const Y = [[-1, 0, 0], [0, 1, 0], [0, 0, -1]];
const X = [[1, 0, 0], [0, -1, 0], [0, 0, -1]];
const XY = [[-1, 0, 0], [0, -1, 0], [0, 0, 1]];
const FIRST = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];

const models: JoinedModel[] = [
  {
    stillJoined: {
      list: [
        { kind: "tab", at: [20, 10], thickest: 1, left: 0.4, cutIntoFrom: 2 },
        { kind: "tab", at: [100, 10], thickest: 1, left: null },
        { kind: "other", at: [5, 30], thickest: 0.36 },
      ],
    },
  },
  {},
];

describe("the thickness on a ring", () => {
  it("has one decimal at least and two at most", () => {
    expect(thicknessLabel(1)).toBe("1.0 mm");
    expect(thicknessLabel(0.4)).toBe("0.4 mm");
    expect(thicknessLabel(0.36)).toBe("0.36 mm");
    expect(thicknessLabel(0.3600001)).toBe("0.36 mm");
  });

  it("is what is left of a tab cut into, else the thickest it holds by", () => {
    expect(placeThickness({ kind: "tab", at: [0, 0], thickest: 1, left: 0.4, cutIntoFrom: 2 })).toBe(0.4);
    expect(placeThickness({ kind: "tab", at: [0, 0], thickest: 1, left: null })).toBe(1);
    expect(placeThickness({ kind: "tab", at: [0, 0], thickest: 1, left: 0.9 })).toBe(1);
    expect(placeThickness({ kind: "other", at: [0, 0], thickest: 0.36, left: 0.1 })).toBe(0.36);
    expect(placeThickness({ at: [0, 0] })).toBeNull();
  });
});

describe("the rings of what still joins", () => {
  it("are in the drawing's frame on the first side", () => {
    const rings = ringsOf(models, sideUpLie([{ side: { rotation: FIRST } }], 1), board);
    expect(rings.map((r) => r.at)).toEqual([[20, 10], [100, 10], [5, 30]]);
    expect(rings.map((r) => r.label)).toEqual(["0.4 mm", "1.0 mm", "0.36 mm"]);
    expect(rings.map((r) => [r.model, r.place])).toEqual([[0, 0], [0, 1], [0, 2]]);
  });

  it("are turned end for end across X after a turn about Y", () => {
    const flips = sideUpLie([{ side: { rotation: FIRST } }, { side: { rotation: Y } }], 2);
    expect(ringsOf(models, flips, board).map((r) => r.at)).toEqual([[100, 10], [20, 10], [115, 30]]);
  });

  it("are turned end for end across Y after a turn about X", () => {
    const flips = sideUpLie([{ side: { rotation: FIRST } }, { side: { rotation: X } }], 2);
    expect(ringsOf(models, flips, board).map((r) => r.at)).toEqual([[20, 50], [100, 50], [5, 30]]);
  });

  it("are turned both ways after a second turn", () => {
    const flips = sideUpLie([{ side: { rotation: XY } }], 1);
    expect(ringsOf(models, flips, board).map((r) => r.at)).toEqual([[100, 50], [20, 50], [115, 30]]);
  });

  it("are none for a part with nothing said, a list with no places, or a lie the core does not build", () => {
    expect(ringsOf([{}, { stillJoined: null }, { stillJoined: { list: [] } }], sideUpLie(undefined, 0), board)).toEqual([]);
    expect(ringsOf(undefined, sideUpLie(undefined, 0), board)).toEqual([]);
    // With an edge up (the front edge, about X by 270) a part's joins are not on the drawing's frame.
    const edgeUp = [[1, 0, 0], [0, 0, 1], [0, -1, 0]];
    expect(ringsOf(models, sideUpLie([{ side: { rotation: edgeUp } }], 1), board)).toEqual([]);
  });

  it("are laid where the material lies after a quarter spin left, which is no turn over: h - y, x", () => {
    const spun = [[0, -1, 0], [1, 0, 0], [0, 0, 1]];
    expect(ringsOf(models, sideUpLie([{ side: { rotation: spun } }], 1), board).map((r) => r.at)).toEqual([[50, 20], [50, 100], [30, 5]]);
    // The same places, spun the other way and back, are where they were.
    const right = [[0, 1, 0], [-1, 0, 0], [0, 0, 1]];
    expect(ringsOf(models, sideUpLie([{ side: { rotation: right } }], 1), board).map((r) => r.at)).toEqual([[10, 100], [10, 20], [30, 115]]);
  });

  it("are laid by the whole rotation for a turn over and a spin together", () => {
    const sideways = [[0, 1, 0], [1, 0, 0], [0, 0, -1]];
    expect(ringsOf(models, sideUpLie([{ side: { rotation: sideways } }], 1), board).map((r) => r.at)).toEqual([[10, 20], [10, 100], [30, 5]]);
  });

  it("skip a place with no usable middle", () => {
    const odd = [{ stillJoined: { list: [{ at: [NaN, 1] as [number, number] }, { at: [1, 2] as [number, number], thickest: 0.5 }] } }];
    expect(ringsOf(odd, sideUpLie(undefined, 0), board)).toEqual([{ model: 0, place: 1, at: [1, 2], label: "0.5 mm" }]);
  });

  it("find the one a row asks for", () => {
    const rings = ringsOf(models, sideUpLie(undefined, 0), board);
    expect(rings.map((r) => isRinged(r, { model: 0, place: 1 }))).toEqual([false, true, false]);
    expect(rings.some((r) => isRinged(r, null))).toBe(false);
  });
});

describe("the side up at a point of the list", () => {
  const steps = [{ side: { rotation: FIRST } }, { side: null }, { side: { rotation: Y } }, { side: null }];
  it("is the first lie before any step", () => {
    expect(sideUpLie(steps, 0)).toEqual(FIRST);
  });
  it("is the last lie said at or before the step", () => {
    expect(sideUpLie(steps, 2)).toEqual(FIRST);
    expect(sideUpLie(steps, 3)).toEqual(Y);
    expect(sideUpLie(steps, 4)).toEqual(Y);
  });
  it("is the first lie for a core that names no side", () => {
    expect(sideUpLie([{}, {}], 2)).toEqual(FIRST);
  });
});

describe("looking straight down", () => {
  it("is the camera over its target, within 15 degrees", () => {
    expect(straightDown([5, 5, 80], [5, 5, 0])).toBe(true);
    expect(straightDown([5 + 10, 5, 80], [5, 5, 0])).toBe(true);
    expect(straightDown([5 + 40, 5, 80], [5, 5, 0])).toBe(false);
  });
  it("is not from below, nor from the side", () => {
    expect(straightDown([5, 5, -80], [5, 5, 0])).toBe(false);
    expect(straightDown([80, 5, 0], [5, 5, 0])).toBe(false);
    expect(straightDown([5, 5, 0], [5, 5, 0])).toBe(false);
  });
});

import { ringVisible, ringsAtPoint } from "./joinedRings";

describe("the rings at a point of the list", () => {
  const steps = [{ side: { rotation: FIRST } }, { side: { rotation: Y } }, {}];

  it("are made at the end of the list only", () => {
    expect(ringsAtPoint(models, steps, 0, board)).toEqual([]);
    expect(ringsAtPoint(models, steps, 2, board)).toEqual([]);
    expect(ringsAtPoint(models, steps, 3, board)).toHaveLength(3);
  });
});

describe("which rings are drawn", () => {
  const rings = ringsOf(models, sideUpLie([{ side: { rotation: FIRST } }], 1), board);

  it("is every one while the difference is compared with the part", () => {
    expect(rings.filter((r) => ringVisible(r, null, true))).toHaveLength(3);
    expect(rings.filter((r) => ringVisible(r, { model: 0, place: 1 }, true))).toHaveLength(3);
  });

  it("is only the ringed one while it is not, and none where no place is ringed", () => {
    expect(rings.filter((r) => ringVisible(r, { model: 0, place: 1 }, false)).map((r) => r.place)).toEqual([1]);
    expect(rings.filter((r) => ringVisible(r, null, false))).toEqual([]);
  });
});

describe("a ring of a place read from a cut on an edge", () => {
  it("says how far it is said to and that it is perhaps cut through", () => {
    expect(placeLabel({ at: [1, 1], thickest: 0.4 })).toBe("0.4 mm");
    expect(placeLabel({ at: [1, 1], thickest: 0.4, thickestSaidTo: 0.1 })).toBe("0.4 mm, to 0.1 mm");
    expect(placeLabel({ at: [1, 1], thickest: 0.4, thinnest: 0.4, saidTo: 0.1 })).toBe("0.4 mm, to 0.1 mm");
    expect(placeLabel({ at: [1, 1], thickest: 0.4, thinnest: 0.1, saidTo: 0.1 })).toBe("0.4 mm");
    expect(placeLabel({ at: [1, 1], thickest: 0.1, thickestSaidTo: 0.1, perhapsCutThrough: true })).toBe("0.1 mm, to 0.1 mm, perhaps cut through");
    expect(placeLabel({ at: [1, 1], kind: "tab", thickest: 1, left: 0.08, leftSaidTo: 0.1, cutIntoFrom: 2 })).toBe("0.08 mm, to 0.1 mm, perhaps cut through");
    expect(placeLabel({ at: [1, 1] })).toBe("");
  });
});
