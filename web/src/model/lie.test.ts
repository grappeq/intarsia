import { describe, expect, it } from "vitest";
import { ALL_LIES, ARROW_MOVES, FACES, FACE_WORDS, FIRST_LIE, PAGE_LIE, afterArrow, changeOfTask, changeTo, fewestMoves, frontOf, inverse, isLie, lieAfter, lieKey, mirrorsPlan, movesKey, movesOfTask, moved, overAbout, pageLaid, pointFirst, pointLying, sameLie, sizeLying, standing, swapsAxes, turnFields, upOf, faceShort, type Arrow, type Rot } from "./lie";

const SIZE = [70, 50, 12] as const;
const ABOUT_Y: Rot = [[-1, 0, 0], [0, 1, 0], [0, 0, -1]];
const ABOUT_X: Rot = [[1, 0, 0], [0, -1, 0], [0, 0, -1]];

describe("the 24 lies", () => {
  it("are 24, each a turn without mirroring, no two the same, with the first among them", () => {
    expect(ALL_LIES).toHaveLength(24);
    expect(ALL_LIES.every((lie) => isLie(lie))).toBe(true);
    expect(new Set(ALL_LIES.map((lie) => lieKey(lie) || "first")).size).toBe(24);
    expect(ALL_LIES.some((lie) => sameLie(lie, FIRST_LIE))).toBe(true);
  });

  it("have each face up in four and each face at the front in four", () => {
    for (const face of FACES) expect(ALL_LIES.filter((lie) => upOf(lie) === face)).toHaveLength(4);
    for (const face of FACES) expect(ALL_LIES.filter((lie) => frontOf(lie) === face)).toHaveLength(4);
  });

  it("are told from what is not a lie: a mirror, a shear, a short matrix", () => {
    expect(isLie([[1, 0, 0], [0, 1, 0], [0, 0, -1]])).toBe(false);
    expect(isLie([[1, 1, 0], [0, 1, 0], [0, 0, 1]])).toBe(false);
    expect(isLie([[1, 0, 0], [0, 1, 0]])).toBe(false);
    expect(isLie("nothing")).toBe(false);
  });

  it("have a first lie with no key, and a key for any other that tells them apart", () => {
    expect(lieKey(FIRST_LIE)).toBe("");
    expect(lieKey(null)).toBe("");
    expect(lieKey(ABOUT_Y)).not.toBe(lieKey(ABOUT_X));
  });
});

describe("the moves of the arrows", () => {
  const up = (arrow: Arrow) => upOf(afterArrow(FIRST_LIE, arrow));

  it("bring up the edge the plan says: tip away the front, tip toward the back, roll left the right, roll right the left", () => {
    expect(up("tipAway")).toBe("front");
    expect(up("tipToward")).toBe("back");
    expect(up("rollLeft")).toBe("right");
    expect(up("rollRight")).toBe("left");
  });

  it("are about X by 270 and 90, about Y by 270 and 90, about Z by 90 and 270", () => {
    expect(ARROW_MOVES.tipAway).toEqual({ about: "x", angle: 270 });
    expect(ARROW_MOVES.tipToward).toEqual({ about: "x", angle: 90 });
    expect(ARROW_MOVES.rollLeft).toEqual({ about: "y", angle: 270 });
    expect(ARROW_MOVES.rollRight).toEqual({ about: "y", angle: 90 });
    expect(ARROW_MOVES.spinLeft).toEqual({ about: "z", angle: 90 });
    expect(ARROW_MOVES.spinRight).toEqual({ about: "z", angle: 270 });
  });

  it("spin the material on the bed: the face up stays, the left edge comes to the front for a spin left", () => {
    const left = afterArrow(FIRST_LIE, "spinLeft");
    expect(upOf(left)).toBe("top");
    expect(frontOf(left)).toBe("left");
    expect(frontOf(afterArrow(FIRST_LIE, "spinRight"))).toBe("right");
    // Counter-clockwise seen from above: the edge on the right goes to the back.
    expect(sameLie(left, [[0, -1, 0], [1, 0, 0], [0, 0, 1]])).toBe(true);
  });

  it("come back where they began after four of a kind, and an arrow and its opposite undo one another", () => {
    for (const arrow of Object.keys(ARROW_MOVES) as Arrow[]) {
      let lie = FIRST_LIE;
      for (let i = 0; i < 4; i++) lie = afterArrow(lie, arrow);
      expect(sameLie(lie, FIRST_LIE), arrow).toBe(true);
    }
    expect(sameLie(afterArrow(afterArrow(FIRST_LIE, "tipAway"), "tipToward"), FIRST_LIE)).toBe(true);
    expect(sameLie(afterArrow(afterArrow(FIRST_LIE, "rollLeft"), "rollRight"), FIRST_LIE)).toBe(true);
    expect(sameLie(afterArrow(afterArrow(FIRST_LIE, "spinLeft"), "spinRight"), FIRST_LIE)).toBe(true);
  });

  it("make a move from how it lies now: tipping away twice is turning it over about X, whatever the first lie", () => {
    const twice = afterArrow(afterArrow(FIRST_LIE, "tipAway"), "tipAway");
    expect(sameLie(twice, ABOUT_X)).toBe(true);
    // From the face first up spun, tipping away brings up the edge now at the front: the left edge.
    const spun = afterArrow(FIRST_LIE, "spinLeft");
    expect(upOf(afterArrow(spun, "tipAway"))).toBe("left");
  });

  it("reach every one of the 24 lies from the first, by the six arrows", () => {
    const seen = [FIRST_LIE];
    for (let at = 0; at < seen.length; at++)
      for (const arrow of Object.keys(ARROW_MOVES) as Arrow[]) {
        const next = afterArrow(seen[at], arrow);
        if (!seen.some((lie) => sameLie(lie, next))) seen.push(next);
      }
    expect(seen).toHaveLength(24);
  });
});

describe("the fewest moves of a turn", () => {
  it("are none for no change, one for a move, and never more than two", () => {
    expect(fewestMoves(FIRST_LIE)).toEqual([]);
    expect(fewestMoves(ABOUT_Y)).toEqual([{ about: "y", angle: 180 }]);
    expect(fewestMoves(ABOUT_X)).toEqual([{ about: "x", angle: 180 }]);
    for (const lie of ALL_LIES) expect(fewestMoves(lie).length).toBeLessThanOrEqual(2);
  });

  it("make the lie they are for, from the first lie, for all 24", () => {
    for (const lie of ALL_LIES) expect(sameLie(fewestMoves(lie).reduce((on, move) => moved(on, move), FIRST_LIE), lie), lieKey(lie)).toBe(true);
  });

  it("are two for the lies no move makes, the tip or roll first and the spin second", () => {
    const frontSpun = moved(moved(FIRST_LIE, ARROW_MOVES.tipAway), ARROW_MOVES.spinLeft);
    expect(fewestMoves(frontSpun)).toEqual([ARROW_MOVES.tipAway, ARROW_MOVES.spinLeft]);
    // The face underneath brought up is the turn over about Y, then the spin.
    const underSpun = moved(ABOUT_Y, ARROW_MOVES.spinRight);
    expect(fewestMoves(changeTo(FIRST_LIE, underSpun))).toEqual([{ about: "y", angle: 180 }, ARROW_MOVES.spinRight]);
  });

  it("are the moves of one turn after another lie: the change from it to the other", () => {
    for (const from of ALL_LIES)
      for (const to of ALL_LIES) {
        const change = changeTo(from, to);
        expect(sameLie(fewestMoves(change).reduce((on, move) => moved(on, move), from), to)).toBe(true);
      }
  });
});

describe("the turn step written for a change of lie", () => {
  it("is a turn over about X or Y by 180 as it always was, a move about and angle", () => {
    expect(turnFields(ABOUT_Y)).toEqual({ about: "y", angle: 180 });
    expect(turnFields(ABOUT_X)).toEqual({ about: "x", angle: 180 });
    expect(turnFields(afterArrow(FIRST_LIE, "tipAway"))).toEqual({ about: "x", angle: 270 });
  });

  it("is two moves for a lie of two, and a quarter spin left and right again for no change", () => {
    expect(turnFields(moved(moved(FIRST_LIE, ARROW_MOVES.tipAway), ARROW_MOVES.spinLeft))).toEqual({ moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] });
    expect(turnFields(FIRST_LIE)).toEqual({ moves: [{ about: "z", angle: 90 }, { about: "z", angle: 270 }] });
  });

  it("makes, read back, the change it was written for, for all 24", () => {
    for (const lie of ALL_LIES) expect(sameLie(changeOfTask(turnFields(lie)), lie)).toBe(true);
  });
});

describe("the lie a turn step comes to", () => {
  it("is read from one move or from moves, in order", () => {
    expect(movesOfTask({ about: "y", angle: 180 })).toEqual([{ about: "y", angle: 180 }]);
    expect(movesOfTask({ moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] })).toHaveLength(2);
    expect(sameLie(lieAfter(FIRST_LIE, { about: "z", angle: 90 }), afterArrow(FIRST_LIE, "spinLeft"))).toBe(true);
    expect(sameLie(lieAfter(FIRST_LIE, { moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] }), moved(moved(FIRST_LIE, ARROW_MOVES.tipAway), ARROW_MOVES.spinLeft))).toBe(true);
  });

  it("is made from the lie before it: each move as it lies when it is made", () => {
    const front = afterArrow(FIRST_LIE, "tipAway");
    // Tipped away again: the face now at the front comes up, which is the face first underneath.
    expect(upOf(lieAfter(front, { about: "x", angle: 270 }))).toBe("bottom");
  });

  it("is no change for what holds no move that can be read", () => {
    expect(movesOfTask({})).toEqual([]);
    expect(movesOfTask({ about: "w" as never, angle: 90 })).toEqual([]);
    expect(movesOfTask({ about: "x", angle: 45 })).toEqual([]);
    expect(movesOfTask({ moves: [] })).toEqual([]);
    expect(movesOfTask({ moves: [{ about: "x", angle: 10 as never }] })).toEqual([]);
    expect(sameLie(changeOfTask({}), FIRST_LIE)).toBe(true);
  });

  it("is a turn over for about X or Y by 180, and for two quarter turns that come to one", () => {
    expect(overAbout({ about: "y", angle: 180 })).toBe("y");
    expect(overAbout({ about: "x", angle: 180 })).toBe("x");
    expect(overAbout({ moves: [{ about: "x", angle: 90 }, { about: "x", angle: 90 }] })).toBe("x");
    expect(overAbout({ about: "x", angle: 90 })).toBeNull();
    expect(overAbout({ about: "z", angle: 180 })).toBeNull();
    expect(overAbout({ moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] })).toBeNull();
  });

  it("has a key that changes with any change of the moves, and is what it was for a turn over", () => {
    expect(movesKey({ about: "y", angle: 180 })).toBe("y180");
    const keys = [movesKey({ about: "y", angle: 180 }), movesKey({ about: "x", angle: 180 }), movesKey({ about: "x", angle: 90 }), movesKey({ about: "z", angle: 90 }), movesKey({ moves: [{ about: "x", angle: 90 }, { about: "z", angle: 90 }] }), movesKey({ moves: [{ about: "z", angle: 90 }, { about: "x", angle: 90 }] }), movesKey({ moves: [{ about: "x", angle: 90 }, { about: "z", angle: 180 }] })];
    expect(new Set(keys).size).toBe(keys.length);
  });
});

describe("where a point lies", () => {
  it("is w - x, y, t - z about Y; x, h - y, t - z about X; h - y, x, z spun a quarter left", () => {
    expect(pointLying(ABOUT_Y, SIZE, [10, 20, 3])).toEqual([60, 20, 9]);
    expect(pointLying(ABOUT_X, SIZE, [10, 20, 3])).toEqual([10, 30, 9]);
    expect(pointLying(afterArrow(FIRST_LIE, "spinLeft"), SIZE, [10, 20, 3])).toEqual([30, 10, 3]);
  });

  it("goes back by the inverse, for all 24", () => {
    for (const lie of ALL_LIES) {
      const lying = pointLying(lie, SIZE, [10, 20, 3]);
      expect(pointFirst(lie, SIZE, lying)).toEqual([10, 20, 3]);
      // The material's own size as it lies holds every point.
      const size = sizeLying(lie, SIZE);
      lying.forEach((v, i) => {
        expect(v).toBeGreaterThanOrEqual(0);
        expect(v).toBeLessThanOrEqual(size[i]);
      });
    }
  });

  it("has the size as it lies: a quarter spin swaps width and depth, an edge up stands the material on it", () => {
    expect(sizeLying(afterArrow(FIRST_LIE, "spinLeft"), SIZE)).toEqual([50, 70, 12]);
    expect(sizeLying(afterArrow(FIRST_LIE, "tipAway"), SIZE)).toEqual([70, 12, 50]);
    expect(sizeLying(afterArrow(FIRST_LIE, "rollLeft"), SIZE)).toEqual([12, 50, 70]);
    expect(sizeLying(ABOUT_Y, SIZE)).toEqual([70, 50, 12]);
  });

  it("tells a lie with an edge up, one that swaps the axes and one that mirrors the plan", () => {
    expect(standing(afterArrow(FIRST_LIE, "tipAway"))).toBe(false);
    expect(standing(ABOUT_Y)).toBe(true);
    expect(swapsAxes(afterArrow(FIRST_LIE, "spinLeft"))).toBe(true);
    expect(swapsAxes(ABOUT_Y)).toBe(false);
    expect(mirrorsPlan(ABOUT_Y)).toBe(true);
    expect(mirrorsPlan(afterArrow(FIRST_LIE, "spinLeft"))).toBe(false);
    expect(mirrorsPlan(FIRST_LIE)).toBe(false);
  });

  it("is undone by the inverse lie", () => {
    for (const lie of ALL_LIES) expect(sameLie(changeTo(lie, lie), FIRST_LIE) && sameLie(inverse(inverse(lie)), lie)).toBe(true);
  });
});

describe("the page of a face", () => {
  it("is the lie that brings the edge up from the first, and the first for the top and the bottom", () => {
    for (const face of FACES) expect(upOf(PAGE_LIE[face]), face).toBe(face === "bottom" ? "top" : face);
  });

  it("lays a face's shapes by the lie after the page's own, on the page's size, where the face is up", () => {
    const spun = moved(PAGE_LIE.left, ARROW_MOVES.spinRight);
    const laid = pageLaid("left", spun, SIZE)!;
    expect(laid.size).toEqual([12, 50, 70]);
    expect(sameLie(laid.lie, afterArrow(FIRST_LIE, "spinRight"))).toBe(true);
    expect(pageLaid("bottom", ABOUT_Y, SIZE)).toEqual({ lie: ABOUT_Y, size: [70, 50, 12] });
    expect(pageLaid("front", ABOUT_Y, SIZE)).toBeNull();
  });
});

describe("the faces' words", () => {
  it("are the core's, and shorten to a face by its name", () => {
    expect(FACE_WORDS.top).toBe("the face first up");
    expect(FACE_WORDS.bottom).toBe("the face first underneath");
    expect(FACE_WORDS.front).toBe("the front edge");
    expect(faceShort("front")).toBe("front edge");
    expect(faceShort("bottom")).toBe("face first underneath");
  });
});

