import { describe, expect, it } from "vitest";
import { DEFLECTION, TURN, UPS, deflectionOf, stood, thinnest, upOf, type P } from "./turn";

const X: P = { x: 1, y: 0, z: 0 };
const Y: P = { x: 0, y: 1, z: 0 };
const Z: P = { x: 0, y: 0, z: 1 };
const AXES: Record<string, P> = { x: X, y: Y, z: Z };
const cross = (a: P, b: P): P => ({ x: a.y * b.z - a.z * b.y, y: a.z * b.x - a.x * b.z, z: a.x * b.y - a.y * b.x });
const dot = (a: P, b: P) => a.x * b.x + a.y * b.y + a.z * b.z;
/** Without the difference between 0 and -0, which a turn leaves and which means nothing. */
const plain = (p: P): P => ({ x: p.x + 0, y: p.y + 0, z: p.z + 0 });

describe("turning a part so that up is +Z", () => {
  it("sends the side named to +Z", () => {
    for (const up of UPS) {
      const axis = AXES[up[1]];
      const sign = up[0] === "+" ? 1 : -1;
      const named = { x: axis.x * sign, y: axis.y * sign, z: axis.z * sign };
      expect(plain(TURN[up](named)), up).toEqual(Z);
    }
  });

  it("turns and does not mirror", () => {
    for (const up of UPS) {
      const [x, y, z] = [TURN[up](X), TURN[up](Y), TURN[up](Z)];
      // The three axes keep their lengths, stay square to each other, and keep their hand.
      for (const a of [x, y, z]) expect(dot(a, a), up).toBe(1);
      expect(dot(x, y) + 0, up).toBe(0);
      expect(plain(cross(x, y)), up).toEqual(plain(z));
    }
  });
});

describe("which way is up, as typed", () => {
  it("takes the six sides and auto", () => {
    for (const up of UPS) expect(upOf(up)).toBe(up);
    expect(upOf("auto")).toBe("auto");
    expect(upOf(null)).toBe("auto");
    expect(upOf("")).toBe("auto");
  });

  it("takes a side whose plus sign an address turned into a space, or left out", () => {
    expect(upOf(" z")).toBe("+z");
    expect(upOf("y")).toBe("+y");
    expect(upOf("X")).toBe("+x");
    expect(upOf("-Y")).toBe("-y");
  });

  it("refuses anything else", () => {
    for (const text of ["sideways", "+w", "--z", "z+", "+", "-", "0"]) expect(upOf(text), text).toBeNull();
  });
});

describe("how fine the triangles are, as typed", () => {
  it("is the usual when nothing is typed", () => {
    expect(deflectionOf(null)).toBe(DEFLECTION.usual);
    expect(deflectionOf("")).toBe(DEFLECTION.usual);
  });

  it("takes a number between the finest and the coarsest", () => {
    expect(deflectionOf("0.05")).toBe(0.05);
    expect(deflectionOf(String(DEFLECTION.least))).toBe(DEFLECTION.least);
    expect(deflectionOf(String(DEFLECTION.most))).toBe(DEFLECTION.most);
  });

  it("refuses what is no number, nothing, less than nothing, or finer than takes minutes", () => {
    for (const text of ["abc", "0", "-1", "NaN", "Infinity", "0.00001", "100", "1e-9"]) expect(deflectionOf(text), text).toBeNull();
  });
});

describe("the side a part is thinnest along", () => {
  it("is the smallest of its sizes", () => {
    expect(thinnest([80, 60, 12])).toBe("+z");
    expect(thinnest([53.75, 3, 85.5])).toBe("+y");
    expect(thinnest([2, 30, 40])).toBe("+x");
  });

  it("is the first of x, y, z when two are as thin", () => {
    expect(thinnest([10, 10, 50])).toBe("+x");
    expect(thinnest([50, 10, 10])).toBe("+y");
  });
});

describe("a mesh's triangles, turned and stood", () => {
  // Two triangles sharing an edge: a square from z = 5 to z = 7 in the file.
  const positions = [0, 0, 5, 4, 0, 5, 4, 3, 7, 0, 3, 7];
  const indices = [0, 1, 2, 0, 2, 3];

  it("are nine numbers each, in the order of the indices, stood on z = 0", () => {
    expect(Array.from(stood(positions, indices, "+z"))).toEqual([
      0, 0, 0, 4, 0, 0, 4, 3, 2, //
      0, 0, 0, 4, 3, 2, 0, 3, 2,
    ]);
  });

  it("are turned before they are stood", () => {
    // Upside down: what was highest is lowest, and y is turned with it.
    const turned = Array.from(stood(positions, indices, "-z"), (n) => n + 0);
    expect(turned.slice(0, 9)).toEqual([0, 0, 2, 4, 0, 2, 4, -3, 0]);
    // Up along the file's y: the part's height is what its y was.
    const along = stood(positions, indices, "+y");
    const heights = Array.from(along).filter((_, i) => i % 3 === 2);
    expect(Math.min(...heights)).toBe(0);
    expect(Math.max(...heights)).toBe(3);
  });

  it("are none for a mesh of none", () => {
    expect(stood([], [], "+z").length).toBe(0);
  });
});
