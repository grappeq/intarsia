import { afterEach, describe, expect, it } from "vitest";
import { setTurnPoint, turnPoint, turnPointForProject } from "./turnPoint";

describe("the point a turn keeps in place", () => {
  afterEach(() => setTurnPoint({ anchor: 6, zRef: "top" }));

  it("is the bottom-left corner and the top to begin with", () => {
    expect(turnPoint()).toEqual({ anchor: 6, zRef: "top" });
  });

  it("changes one part of it at a time", () => {
    setTurnPoint({ anchor: 4 });
    expect(turnPoint()).toEqual({ anchor: 4, zRef: "top" });
    setTurnPoint({ zRef: "middle" });
    expect(turnPoint()).toEqual({ anchor: 4, zRef: "middle" });
  });

  it("is the same object while nothing changes", () => {
    const before = turnPoint();
    setTurnPoint({ anchor: 6 });
    expect(turnPoint()).toBe(before);
  });

  it("goes back to its first when another project is opened, and stays while the same one is", () => {
    turnPointForProject("a");
    setTurnPoint({ anchor: 2, zRef: "bottom" });
    turnPointForProject("a");
    expect(turnPoint()).toEqual({ anchor: 2, zRef: "bottom" });
    turnPointForProject("b");
    expect(turnPoint()).toEqual({ anchor: 6, zRef: "top" });
  });
});
