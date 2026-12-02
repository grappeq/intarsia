import { describe, expect, it } from "vitest";
import { DEFAULT_ORIGIN, isDefaultOrigin, markerSizes, originOf, originPoint, originShort, originToKeep, pointName, pointTitle, ORIGIN_XS, ORIGIN_YS } from "./origin";

describe("the work origin", () => {
  it("is bottom left on the top face when nothing is set", () => {
    expect(originOf(undefined)).toEqual(DEFAULT_ORIGIN);
    expect(originOf({ z: "bed" })).toEqual({ x: "left", y: "bottom", z: "bed" });
  });

  it("names its nine points", () => {
    const names = ORIGIN_YS.flatMap((y) => ORIGIN_XS.map((x) => pointName({ x, y })));
    expect(names).toEqual(["bottom left", "bottom middle", "bottom right", "middle left", "centre", "middle right", "top left", "top middle", "top right"]);
    expect(pointTitle({ x: "middle", y: "middle" })).toBe("Centre");
  });

  it("is said short for a card", () => {
    expect(originShort({ x: "right", y: "top", z: "bed" })).toBe("top right, bed");
    expect(originShort(DEFAULT_ORIGIN)).toBe("bottom left, top face");
    expect(isDefaultOrigin(DEFAULT_ORIGIN)).toBe(true);
    expect(isDefaultOrigin({ ...DEFAULT_ORIGIN, z: "bed" })).toBe(false);
  });

  it("is kept only where it differs from the default", () => {
    expect(originToKeep(DEFAULT_ORIGIN)).toBeUndefined();
    expect(originToKeep({ x: "middle", y: "bottom", z: "top" })).toEqual({ x: "middle" });
    expect(originToKeep({ x: "right", y: "top", z: "bed" })).toEqual({ x: "right", y: "top", z: "bed" });
  });

  it("lies at a point of the board in its own frame", () => {
    expect(originPoint(DEFAULT_ORIGIN, 300, 200, 18)).toEqual([0, 0, 0]);
    expect(originPoint({ x: "middle", y: "middle", z: "top" }, 300, 200, 18)).toEqual([150, 100, 0]);
    expect(originPoint({ x: "right", y: "top", z: "bed" }, 300, 200, 18)).toEqual([300, 200, -18]);
  });
});

describe("the origin's marker in the drawing", () => {
  it("is the same size on screen on a small board as on a large one", () => {
    // A 48 mm board drawn 450 px wide is some 0.13 mm a pixel; a 600 mm one, 1.4 mm.
    for (const pixel of [0.13, 1.4]) {
      const sizes = markerSizes(pixel);
      expect(sizes.halo / pixel).toBeCloseTo(3);
      expect(sizes.font / pixel).toBeCloseTo(11);
      expect(sizes.arrow / pixel).toBeCloseTo(28);
    }
  });

  it("leaves the white edge round its labels to the drawing, not to the stylesheet", async () => {
    // Read as a file: the tests run without a browser, where a stylesheet imported is empty.
    const fs: { readFileSync(path: URL, encoding: "utf8"): string } = await import("node:" + "fs");
    const css = fs.readFileSync(new URL("../app.css", import.meta.url), "utf8");
    // The drawing's units are millimetres: a stylesheet's 3px edge was 3 mm round
    // 1.4 mm letters on a small board, and swelled into white shapes over it.
    const rules = [...css.matchAll(/([^{}]*\.origin-marker[^{}]*)\{([^}]*)\}/g)];
    expect(rules.length).toBeGreaterThan(0);
    for (const [, selector, body] of rules) {
      if (/\btext\b|label/.test(selector)) expect(body).not.toMatch(/stroke-width|font-size/);
    }
  });
});
