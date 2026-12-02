import { describe, expect, it } from "vitest";
import { DEFAULT_ORIGIN, isDefaultOrigin, originOf, originPoint, originShort, originToKeep, pointName, pointTitle, ORIGIN_XS, ORIGIN_YS } from "./origin";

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
