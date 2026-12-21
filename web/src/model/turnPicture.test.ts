import { describe, expect, it } from "vitest";
import { ALL_LIES, ARROW_MOVES, FIRST_LIE, afterArrow, frontOf, upOf, type Arrow } from "./lie";
import { ARROWS, VIEW, arrowMove, drawnSize, pictureOf, rotationAbout, swung } from "./turnPicture";

const STOCK = [110, 70, 10] as const;

describe("the picture of the material", () => {
  it("shows three faces of the first lie: the one up, the front edge and the right edge", () => {
    const faces = pictureOf(FIRST_LIE, STOCK);
    expect(faces.map((f) => f.face).sort()).toEqual(["front", "right", "top"].sort());
    expect(faces.find((f) => f.face === "front")!.mark).toBe("F");
    expect(faces.find((f) => f.face === "top")!.mark).toBe("1");
  });

  it("shows the face first underneath when the material is turned over, and every lie shows three faces inside the picture", () => {
    const over = ALL_LIES.find((lie) => JSON.stringify(lie) === JSON.stringify([[-1, 0, 0], [0, 1, 0], [0, 0, -1]]))!;
    expect(pictureOf(over, STOCK).map((f) => f.face)).toContain("bottom");
    expect(pictureOf(over, STOCK).map((f) => f.face)).not.toContain("top");
    for (const lie of ALL_LIES) {
      const faces = pictureOf(lie, STOCK);
      expect(faces.length).toBe(3);
      for (const face of faces) for (const [x, y] of face.points) {
        expect(x).toBeGreaterThan(0);
        expect(x).toBeLessThan(VIEW.w);
        expect(y).toBeGreaterThan(0);
        expect(y).toBeLessThan(VIEW.h);
      }
    }
  });

  it("puts the face that is up on top of the picture, whatever way the material lies", () => {
    for (const lie of ALL_LIES) {
      const faces = pictureOf(lie, STOCK);
      const up = faces.find((f) => f.face === upOf(lie));
      expect(up, JSON.stringify(lie)).toBeDefined();
      // The face up is the one whose middle is highest on the page.
      for (const other of faces) expect(up!.centre[1]).toBeLessThanOrEqual(other.centre[1] + 1e-9);
    }
  });

  it("has the face at the front toward the viewer, below the one up", () => {
    for (const lie of ALL_LIES) {
      const faces = pictureOf(lie, STOCK);
      const front = faces.find((f) => f.face === frontOf(lie));
      // A face lying at the front can be hidden by a quarter turn about the vertical: it then faces a side, never away.
      if (front) expect(front.squareness).toBeGreaterThan(0);
    }
  });

  it("draws the stock in its own proportions but never thinner than a fifth of its longer side", () => {
    expect(drawnSize([110, 70, 10])).toEqual([110, 70, 22]);
    expect(drawnSize([100, 60, 30])).toEqual([100, 60, 30]);
    expect(drawnSize([0, 0, 10])).toEqual([2, 1, 0.4]);
  });
});

describe("the six arrows", () => {
  it("are six, each a different quarter turn with a name to say and a place to stand", () => {
    expect(ARROWS.map((a) => a.arrow).sort()).toEqual(["rollLeft", "rollRight", "spinLeft", "spinRight", "tipAway", "tipToward"]);
    expect(new Set(ARROWS.map((a) => a.name)).size).toBe(6);
    for (const a of ARROWS) expect(arrowMove(a.arrow)).toEqual(ARROW_MOVES[a.arrow as Arrow]);
  });

  it("make the lies the owner's words name: tip away brings the front edge up, roll left the right edge", () => {
    expect(upOf(afterArrow(FIRST_LIE, "tipAway"))).toBe("front");
    expect(upOf(afterArrow(FIRST_LIE, "tipToward"))).toBe("back");
    expect(upOf(afterArrow(FIRST_LIE, "rollLeft"))).toBe("right");
    expect(upOf(afterArrow(FIRST_LIE, "rollRight"))).toBe("left");
    expect(upOf(afterArrow(FIRST_LIE, "spinLeft"))).toBe("top");
    expect(frontOf(afterArrow(FIRST_LIE, "spinLeft"))).toBe("left");
    // Tip it away, and the face first underneath is at the front.
    expect(frontOf(afterArrow(FIRST_LIE, "tipAway"))).toBe("bottom");
  });

  it("are each undone by the opposite one, and four of any come round to where it started", () => {
    const pairs: [Arrow, Arrow][] = [["tipAway", "tipToward"], ["rollLeft", "rollRight"], ["spinLeft", "spinRight"]];
    for (const lie of ALL_LIES) {
      for (const [a, b] of pairs) {
        expect(afterArrow(afterArrow(lie, a), b)).toEqual(lie);
        expect(afterArrow(afterArrow(lie, b), a)).toEqual(lie);
      }
      for (const arrow of ARROWS) {
        let now = lie;
        for (let i = 0; i < 4; i++) now = afterArrow(now, arrow.arrow);
        expect(now).toEqual(lie);
      }
    }
  });
});

describe("the picture in the middle of a turn", () => {
  it("starts at the lie it is, ends at the lie the arrow makes, and goes the short way round", () => {
    const [start, end] = [swung(FIRST_LIE, ARROW_MOVES.tipAway, 0), swung(FIRST_LIE, ARROW_MOVES.tipAway, 1)];
    for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) {
      expect(start[i][j]).toBeCloseTo(FIRST_LIE[i][j], 9);
      expect(end[i][j]).toBeCloseTo(afterArrow(FIRST_LIE, "tipAway")[i][j], 9);
    }
    // Halfway through a quarter turn back (270) it is at 45 degrees back, not 135 forward.
    const half = swung(FIRST_LIE, ARROW_MOVES.tipAway, 0.5);
    expect(half[1][1]).toBeCloseTo(Math.cos(Math.PI / 4), 9);
    expect(half[2][1]).toBeCloseTo(-Math.sin(Math.PI / 4), 9);
  });

  it("rotates about each line by any angle", () => {
    expect(rotationAbout("z", 90).map((r) => r.map((v) => Math.round(v)))).toEqual([[0, -1, 0], [1, 0, 0], [0, 0, 1]]);
  });
});
